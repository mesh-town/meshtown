//! The hold tunnel of the service: while the VPN is stopped, the programs that are not on the list leave through
//! the physical interface by the service's own SOCKS server (`direct`), and tun2proxy sends only them there.
//! It runs on its own OS thread with its own runtime, so `start` and `stop` are synchronous.

use std::future::Future;
use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{anyhow, Result};
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;

use crate::node::output::say;
use crate::tunnel::apps::AppList;
use crate::tunnel::service::hold::Hold;
use crate::tunnel::service::real::unix_files::{adopt_or_backup, erase_mark, put_back, write_mark};
use crate::tunnel::state::DnsBackup;

use super::direct;

/// The network as the hold tunnel sees it: the interface that leads out and its router. A change of either part
/// means the tunnel has to be built again. How the system tells it is in the module of that system.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Net {
    pub(crate) iface: String,
    pub(crate) router: IpAddr,
}

/// What one look at the network showed. "No network" and "no answer" differ: a silent system says nothing about
/// the network, so a live tunnel stays as it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Look {
    /// The system answered: this is the primary interface and its router.
    Net(Net),
    /// The system answered: there is no primary interface.
    Down,
    /// The system did not answer (failed, did not start or was too slow).
    Silent,
}

/// How long `stop` waits for the tunnel to give the routes and the DNS back.
pub(in crate::tunnel::service) const STOP_WAIT: Duration = Duration::from_secs(10);

/// The tunnel seam: SOCKS address, list, token, physical interface, name of the tunnel device.
type TunnelSeam = Box<
    dyn Fn(SocketAddr, AppList, CancellationToken, String, String) -> Fut<Result<()>> + Send + Sync,
>;

/// The DNS put-back seam: the copy goes in, the system says whether it took.
type RestoreSeam = Box<dyn Fn(&DnsBackup) -> std::io::Result<()> + Send + Sync>;

/// The DNS read-back seam: the copy goes in, the settings the system shows now come out.
type NowSeam = Box<dyn Fn(&DnsBackup) -> DnsBackup + Send + Sync>;

type Fut<T> = Pin<Box<dyn Future<Output = T>>>;

/// What the loop touches outside itself; tests put their own in.
pub(in crate::tunnel::service) struct Seams {
    /// The network now: the primary interface and router, no network, or no answer.
    pub(in crate::tunnel::service) net: Box<dyn Fn() -> Fut<Look> + Send + Sync>,
    /// The tunnel to the SOCKS address with the list on the interface, until the token is cancelled.
    pub(in crate::tunnel::service) tunnel: TunnelSeam,
    /// How often a live tunnel compares the network with the one it was built for.
    pub(in crate::tunnel::service) poll: Duration,
    pub(in crate::tunnel::service) backup: Box<dyn Fn() -> DnsBackup + Send + Sync>,
    /// What the system shows once the copy was put back (it gets the copy).
    pub(in crate::tunnel::service) now: NowSeam,
    pub(in crate::tunnel::service) restore: RestoreSeam,
    pub(in crate::tunnel::service) pause: Duration,
    pub(in crate::tunnel::service) stop_wait: Duration,
    pub(in crate::tunnel::service) dns_file: PathBuf,
    /// Where the device name of the running tunnel is recorded for the node.
    pub(in crate::tunnel::service) tun_file: PathBuf,
    /// Raised when a copy of the DNS is taken: a stale file's put-back then stands aside.
    pub(in crate::tunnel::service) started: &'static AtomicBool,
}

/// A live hold tunnel: the list it was started with, its token and the signal of its end.
pub(super) struct Running {
    apps: Vec<String>,
    stop: CancellationToken,
    ended: mpsc::Receiver<()>,
}

impl Running {
    /// The thread is still there and not told to leave: its end is neither announced nor, by a panic, silently dropped.
    fn alive(&self) -> bool {
        !self.stop.is_cancelled() && matches!(self.ended.try_recv(), Err(mpsc::TryRecvError::Empty))
    }
}

pub(super) type HeldState = Mutex<Option<Running>>;

static HELD: HeldState = Mutex::new(None);

/// Runs `f`, which may wait for a thread, without holding up the other tasks of a multi-thread runtime.
pub(in crate::tunnel::service) fn blocking<T>(f: impl FnOnce() -> T) -> T {
    use tokio::runtime::{Handle, RuntimeFlavor};
    match Handle::try_current().map(|h| h.runtime_flavor()) {
        Ok(RuntimeFlavor::MultiThread) => tokio::task::block_in_place(f),
        _ => f(),
    }
}

/// Starts the hold tunnel on the device `tun` for the list of `hold`; the same list while it runs: nothing,
/// another: it is restarted.
pub(crate) fn start(hold: &Hold, tun: &str) {
    start_with(&HELD, Arc::new(Seams::system()), hold, tun);
}

/// Stops the hold tunnel and waits for it to leave; none running is fine.
pub(crate) fn stop() -> Result<()> {
    stop_with(&HELD, STOP_WAIT)
}

pub(super) fn start_with(state: &HeldState, seams: Arc<Seams>, hold: &Hold, tun: &str) {
    let mut slot = state.lock().unwrap_or_else(|e| e.into_inner());
    if slot
        .as_ref()
        .is_some_and(|r| r.apps == hold.apps && r.alive())
    {
        return;
    }
    if let Err(e) = stop_locked(&mut slot, seams.stop_wait) {
        say("hold", format!("cannot restart the hold tunnel: {e:#}"));
        return;
    }
    *slot = Some(spawn_thread(seams, hold.apps.clone(), tun.to_string()));
}

pub(super) fn stop_with(state: &HeldState, wait: Duration) -> Result<()> {
    let mut slot = state.lock().unwrap_or_else(|e| e.into_inner());
    stop_locked(&mut slot, wait)
}

/// A tunnel that does not leave in time stays on record: it is still running.
fn stop_locked(slot: &mut Option<Running>, wait: Duration) -> Result<()> {
    let Some(running) = slot.take() else {
        return Ok(());
    };
    running.stop.cancel();
    match running.ended.recv_timeout(wait) {
        Err(RecvTimeoutError::Timeout) => {
            *slot = Some(running);
            Err(anyhow!("the hold tunnel did not stop in {wait:?}"))
        }
        _ => Ok(()),
    }
}

fn spawn_thread(seams: Arc<Seams>, apps: Vec<String>, tun: String) -> Running {
    let stop = CancellationToken::new();
    let (done, ended) = mpsc::channel();
    let token = stop.clone();
    let list = apps.clone();
    std::thread::spawn(move || {
        run_thread(seams, list, tun, token);
        let _ = done.send(());
    });
    Running { apps, stop, ended }
}

fn run_thread(seams: Arc<Seams>, apps: Vec<String>, tun: String, stop: CancellationToken) {
    match hold_runtime() {
        Ok(runtime) => runtime.block_on(cycle(&seams, &apps, &tun, &stop)),
        Err(e) => say("hold", format!("no runtime for the hold tunnel: {e}")),
    }
}

/// The runtime of the hold tunnel: multi-thread with one worker. The TCP streams of the userspace stack call
/// `block_in_place` when they are dropped, which panics on a current-thread runtime and aborts the service.
fn hold_runtime() -> std::io::Result<tokio::runtime::Runtime> {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
}

/// The waiting is over when `stop` is cancelled; false then.
async fn pause(seams: &Seams, stop: &CancellationToken) -> bool {
    tokio::select! {
        () = stop.cancelled() => false,
        () = tokio::time::sleep(seams.pause) => true,
    }
}

async fn cycle(seams: &Seams, apps: &[String], tun: &str, stop: &CancellationToken) {
    while !stop.is_cancelled() {
        // No network, no answer and a tunnel device in the lead all mean: wait and look again.
        let Look::Net(net) = (seams.net)().await else {
            pause(seams, stop).await;
            continue;
        };
        if net.is_tunnel() {
            pause(seams, stop).await;
            continue;
        }
        run_once(seams, &net, apps, tun, stop).await;
        pause(seams, stop).await;
    }
}

/// Returns when the network is no longer `built`, or `run` is cancelled.
async fn network_changed(seams: &Seams, built: &Net, run: &CancellationToken) {
    loop {
        tokio::select! {
            () = run.cancelled() => return,
            () = tokio::time::sleep(seams.poll) => {}
        }
        match (seams.net)().await {
            // No answer says nothing about the network: the tunnel stays.
            Look::Silent => {}
            // A tunnel device in the lead is not another network: the hold's own device must not count.
            Look::Net(now) if now.is_tunnel() => {}
            Look::Net(now) if now == *built => {}
            Look::Net(_) | Look::Down => return,
        }
    }
}

/// One run of the tunnel on the network `net`: the SOCKS server, the DNS copy, the tunnel, then the clean-up.
/// A change of the network cancels the tunnel the usual way (it gives routes and DNS back); the loop builds it again.
async fn run_once(seams: &Seams, net: &Net, apps: &[String], tun: &str, stop: &CancellationToken) {
    let run = stop.child_token();
    let Some((addr, server)) = serve_on(&net.iface, &run).await else {
        return;
    };
    let dns = adopt_or_backup(&seams.dns_file, &seams.backup, seams.started);
    if let Err(e) = write_mark(&seams.tun_file, tun) {
        say("hold", format!("cannot record the tunnel device: {e}"));
    }
    let list = AppList::parse(&apps.join("\n"));
    let tunnel = (seams.tunnel)(addr, list, run.clone(), net.iface.clone(), tun.to_string());
    tokio::pin!(tunnel);
    let result = tokio::select! {
        result = &mut tunnel => result,
        () = network_changed(seams, net, &run) => {
            run.cancel();
            tunnel.await
        }
    };
    run.cancel();
    let _ = server.await;
    erase_mark(&seams.tun_file);
    if let Err(e) = &result {
        say("hold", format!("the hold tunnel ended: {e:#}"));
    }
    put_back(&seams.dns_file, &dns, &seams.restore, || (seams.now)(&dns));
}

/// The SOCKS server on the loopback for the interface; its address and the task.
async fn serve_on(
    iface: &str,
    run: &CancellationToken,
) -> Option<(SocketAddr, tokio::task::JoinHandle<()>)> {
    let config = direct::exit_config(iface);
    let listener = TcpListener::bind("127.0.0.1:0").await;
    let (config, listener) = match (config, listener) {
        (Ok(config), Ok(listener)) => (config, listener),
        (config, listener) => {
            say(
                "hold",
                format!("no SOCKS server: {:?} {:?}", config.err(), listener.err()),
            );
            return None;
        }
    };
    let addr = listener.local_addr().ok()?;
    let task = crate::node::output::spawn(direct::serve(listener, config, run.clone()));
    Some((addr, task))
}

#[cfg(test)]
#[path = "held_tests.rs"]
mod tests;
