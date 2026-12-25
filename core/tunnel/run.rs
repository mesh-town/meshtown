//! The helper's life: check, record, bring the tunnel up, keep it until it is stopped, take everything down.

use std::net::Ipv4Addr;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::Context;
use tokio_util::sync::CancellationToken;

use super::apps::{self, AppList, AppRouter, LiveList, Met};
use super::args::{read_token, HelperArgs, Mode, RunSpec};
use super::control::{serve, Control};
use super::state::{self, TunnelState};
use super::{dns, guard, launch, parent, win_route};

/// The MTU of the TUN device.
const MTU: u16 = 1500;
/// Sessions the tunnel carries at once. With `--exit-on-fatal-error` a session over the limit closes the whole
/// tunnel instead of dropping the new one, so the default of 200 is far too low.
const MAX_SESSIONS: usize = 1024;

/// Runs what the command line asked for.
pub(crate) async fn run_helper(args: HelperArgs) -> anyhow::Result<()> {
    match args.mode() {
        Mode::Restore { state } => restore(&state),
        Mode::Run(spec) => run(spec).await,
    }
}

/// `--restore`: the DNS from the state file, then the file goes. Routes left no trace: they went with the device.
fn restore(path: &Path) -> anyhow::Result<()> {
    let recorded = state::read_owned(path).context("no usable state file to restore from")?;
    dns::restore(&recorded.dns).context("the DNS was not restored")?;
    std::fs::remove_file(path).context("cannot remove the state file")
}

/// A start that fails leaves its reason for the node (`launch::read_start_error`), which waits for the helper.
async fn run(spec: RunSpec) -> anyhow::Result<()> {
    let outcome = start_and_keep(&spec).await;
    if let Err(why) = &outcome {
        launch::write_start_error(&spec.state, &format!("{why:#}"));
    }
    outcome
}

async fn start_and_keep(spec: &RunSpec) -> anyhow::Result<()> {
    let token = read_token(&spec.token_file)?;
    let iface = guard::physical_iface().await?;
    let route_memo = win_route::remember();
    let saved = dns::backup();
    let recorded = TunnelState {
        pid: std::process::id(),
        iface: iface.clone(),
        dns: saved.clone(),
        started: crate::clock::unix_secs(),
    };
    state::write(&spec.state, &recorded).context("cannot write the state file")?;
    let outcome = keep_tunnel(spec, &token, &iface).await;
    win_route::restore(route_memo);
    if outcome.is_err() {
        let _ = dns::restore(&saved);
    }
    let _ = std::fs::remove_file(&spec.state);
    outcome
}

/// The tunnel itself, up to `stop`, the parent's death, a signal or an error.
async fn keep_tunnel(spec: &RunSpec, token: &str, iface: &str) -> anyhow::Result<()> {
    let listener = tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, spec.control))
        .await
        .context("cannot open the control port")?;
    let stop = CancellationToken::new();
    crate::node::output::spawn(serve(listener, Control::new(token, stop.clone(), iface)));
    let parent_watch = parent::watch(spec.parent, stop.clone(), parent::PERIOD, parent::pid_alive);
    crate::node::output::spawn(parent_watch);
    crate::node::output::spawn(stop_on_signal(stop.clone()));
    let list = apps::live(apps_of(spec)?);
    tunnel_until(spec.socks, list, apps::unmet(), stop).await
}

/// Whether the frames of the TUN device carry the 4-byte packet information (the address family) before the
/// packet: on macOS the `utun` device always does, elsewhere it is a bare IP packet.
const fn packet_information() -> bool {
    cfg!(target_os = "macos")
}

/// A start that fails sooner than this is taken for a hiccup of the system (the network state not yet readable).
const EARLY: Duration = Duration::from_secs(3);
/// How many times such a start is tried again, and the pause before each try.
const RETRIES: u32 = 5;
const RETRY_PAUSE: Duration = Duration::from_secs(2);

/// The tunnel itself through tun2proxy, up to `stop` or an error; whatever the end, `stop` is cancelled after it.
/// A start that fails early is tried again (see `retry_early`).
pub(crate) async fn tunnel_until(
    socks: u16,
    apps: LiveList,
    met: Met,
    stop: CancellationToken,
) -> anyhow::Result<()> {
    run_named(socks, apps, met, stop, None).await
}

/// `tunnel_until` on the device called `tun` (`utunN`); none: the system picks the name.
#[cfg(unix)]
pub(crate) async fn tunnel_named(
    socks: u16,
    apps: LiveList,
    stop: CancellationToken,
    tun: Option<String>,
) -> anyhow::Result<()> {
    run_named(socks, apps, apps::unmet(), stop, tun).await
}

async fn run_named(
    socks: u16,
    apps: LiveList,
    met: Met,
    stop: CancellationToken,
    tun: Option<String>,
) -> anyhow::Result<()> {
    let attempt = || {
        once(
            socks,
            apps.clone(),
            met.clone(),
            stop.clone(),
            tun.as_deref(),
        )
    };
    let result = retry_early(RETRIES, EARLY, RETRY_PAUSE, &stop, attempt).await;
    stop.cancel();
    result.context("the tunnel failed")
}

async fn once(
    socks: u16,
    apps: LiveList,
    met: Met,
    stop: CancellationToken,
    tun: Option<&str>,
) -> anyhow::Result<()> {
    let router = router_for(apps, met);
    let args = tun2proxy_args(socks, tun)?;
    tun2proxy::general_run_async_with_router(args, MTU, packet_information(), router, stop)
        .await
        .map(|_| ())
        .map_err(Into::into)
}

/// Runs `attempt`; a failure within `early` of its start, with `stop` not cancelled, is followed by `pause` and
/// another try, `retries` times at most. Any other end is the result.
async fn retry_early<F, Fut>(
    retries: u32,
    early: Duration,
    pause: Duration,
    stop: &CancellationToken,
    mut attempt: F,
) -> anyhow::Result<()>
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = anyhow::Result<()>>,
{
    let mut left = retries;
    loop {
        let began = Instant::now();
        let result = attempt().await;
        if result.is_ok() || stop.is_cancelled() || left == 0 || began.elapsed() >= early {
            return result;
        }
        left -= 1;
        if let Err(e) = &result {
            tracing::warn!("the tunnel failed to start (retries left: {left}): {e:#}");
        }
        tokio::select! {
            () = stop.cancelled() => return result,
            () = tokio::time::sleep(pause) => {}
        }
    }
}

/// The applications the run was asked for; off Windows (where the owner of a connection is not looked up), or
/// without a file, none: every connection goes into the mesh.
fn apps_of(spec: &RunSpec) -> anyhow::Result<AppList> {
    match &spec.apps {
        Some(file) if cfg!(windows) => apps::load(file),
        _ => Ok(AppList::default()),
    }
}

/// Who decides, per connection, between the mesh and the direct way. An empty list: nobody, all go into the mesh.
fn router_for(list: LiveList, met: Met) -> Arc<dyn tun2proxy::SessionRouter> {
    let router = AppRouter::new(list, apps::owner::SystemOwners::default());
    Arc::new(router.meeting(met))
}

/// The tun2proxy options (the device name only when `tun` is given): the node's SOCKS port, virtual DNS, UDP through the node's UDP gateway, routes and DNS.
pub(crate) fn tun2proxy_args(socks: u16, tun: Option<&str>) -> anyhow::Result<tun2proxy::Args> {
    use clap::Parser;
    let proxy = format!("socks5://127.0.0.1:{socks}");
    let max_sessions = MAX_SESSIONS.to_string();
    let mut line = vec![
        "tun2proxy",
        "--proxy",
        proxy.as_str(),
        "--setup",
        "--ipv6-enabled",
        "--dns",
        "virtual",
        "--virtual-dns-pool",
        "198.18.0.0/15",
        "--udpgw-server",
        "240.0.0.1:7300",
        "--exit-on-fatal-error",
        "--max-sessions",
        max_sessions.as_str(),
    ];
    if let Some(name) = tun {
        line.extend(["--tun", name]);
    }
    tun2proxy::Args::try_parse_from(line).map_err(|e| anyhow::anyhow!("tunnel options: {e}"))
}

/// Ctrl-C and, on unix, SIGTERM stop the helper the same way `stop` does.
async fn stop_on_signal(stop: CancellationToken) {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{signal, SignalKind};
        let Ok(mut term) = signal(SignalKind::terminate()) else {
            return;
        };
        tokio::select! {
            _ = term.recv() => {}
            _ = tokio::signal::ctrl_c() => {}
            _ = stop.cancelled() => return,
        }
    }
    #[cfg(not(unix))]
    tokio::select! {
        _ = tokio::signal::ctrl_c() => {}
        _ = stop.cancelled() => return,
    }
    stop.cancel();
}

#[cfg(test)]
#[path = "run_tests.rs"]
mod tests;
