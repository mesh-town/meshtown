//! The service loop on macOS and Linux: the socket, who is let in, the connections, the signals.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use anyhow::Context;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{UnixListener, UnixStream};
use tokio_util::sync::CancellationToken;

use crate::tunnel::service::caller::Caller;
#[cfg(target_os = "linux")]
use crate::tunnel::service::linux::serve_sys as sys;
#[cfg(target_os = "macos")]
use crate::tunnel::service::mac::serve_sys as sys;
use crate::tunnel::service::pipe::serve_connection;
use crate::tunnel::service::proto::{error_line, DATA, NOT_ALLOWED, SOCKET};
use crate::tunnel::service::real::{self, SystemRunner};
use crate::tunnel::service::session::{Runner, Sessions};

/// The file of the data directory with the users of the service, one uid to a line.
const USERS_FILE: &str = "users";

/// Tells the uid and the pid of the process at the other end of a connection.
type Peer = fn(&UnixStream) -> Option<(u32, u32)>;

/// The service: puts back what a service that died left, takes connections until a signal, then takes the
/// tunnel down.
///
/// After a crash the wall from the hold record goes up before the default route comes back (see `restore_in` in
/// `real/unix_files.rs`); in the other order the listed programs leave by the direct path. If the first try to
/// put the wall up fails, it is tried again in the background (`rearm`). When `bind` fails after the wall is up,
/// the service exits and launchd starts it again: the wall stays closed for all programs. This is by design.
pub(crate) async fn run() -> anyhow::Result<()> {
    crate::tunnel::service::log_file::keep(Path::new(DATA));
    let sessions = Arc::new(Sessions::new(SystemRunner));
    let listener = start_up(Arc::new(Real {
        sessions: sessions.clone(),
    }))
    .await?;
    let stop = CancellationToken::new();
    crate::node::output::spawn(stop_on_signal(stop.clone()));
    accept_loop(
        listener,
        PathBuf::from(DATA),
        sessions.clone(),
        stop,
        sys::peer,
    )
    .await;
    sessions.shutdown().await;
    match crate::node::output::spawn_blocking(real::stop_held).await {
        Ok(Ok(())) => {}
        Ok(Err(e)) => {
            crate::node::output::say("hold", format!("cannot stop the hold tunnel: {e:#}"))
        }
        Err(e) => {
            crate::node::output::say("hold", format!("the stop of the hold tunnel failed: {e}"))
        }
    }
    Ok(())
}

/// The steps of the start, apart from `run` so that a test can record their order.
trait Steps: Send + Sync + 'static {
    /// Puts back the DNS settings a dead service left.
    fn restore_dns(&self);
    /// Puts the wall up from the hold record, if there is one.
    fn arm_hold(&self);
    /// Puts back the default route; blocks.
    fn restore_route(&self);
    /// Opens the socket of the service.
    fn bind(&self) -> anyhow::Result<UnixListener>;
}

/// The steps on the real system.
struct Real {
    sessions: Arc<Sessions<SystemRunner>>,
}

impl Steps for Real {
    fn restore_dns(&self) {
        real::restore_stale_dns();
    }

    fn arm_hold(&self) {
        self.sessions.resume();
    }

    fn restore_route(&self) {
        real::restore_default_route();
    }

    fn bind(&self) -> anyhow::Result<UnixListener> {
        sys::bind(Path::new(SOCKET)).context("cannot make the socket of the service")
    }
}

/// The start in its fixed order: DNS, the wall, the route, the socket. A failed `bind` leaves the wall up.
async fn start_up<S: Steps>(steps: Arc<S>) -> anyhow::Result<UnixListener> {
    steps.restore_dns();
    steps.arm_hold();
    let route = steps.clone();
    let _ = crate::node::output::spawn_blocking(move || route.restore_route()).await;
    steps.bind()
}

/// Takes connections until `stop`; the users are read again for every one.
async fn accept_loop<R: Runner>(
    listener: UnixListener,
    data: PathBuf,
    sessions: Arc<Sessions<R>>,
    stop: CancellationToken,
    peer: Peer,
) {
    loop {
        let accepted = tokio::select! {
            _ = stop.cancelled() => return,
            accepted = listener.accept() => accepted,
        };
        match accepted {
            Ok((stream, _)) => {
                crate::node::output::spawn(serve(stream, data.clone(), sessions.clone(), peer));
            }
            Err(e) => {
                tracing::warn!("the connection failed: {e}");
                tokio::time::sleep(std::time::Duration::from_millis(200)).await;
            }
        }
    }
}

/// One connection: a user who is let in is served, any other is told so.
async fn serve<R: Runner>(
    mut stream: UnixStream,
    data: PathBuf,
    sessions: Arc<Sessions<R>>,
    peer: Peer,
) {
    let Some((uid, pid)) = peer(&stream) else {
        return;
    };
    if !admits(uid, &read_users(&data)) {
        let line = format!("{}\n", error_line(NOT_ALLOWED));
        let _ = stream.write_all(line.as_bytes()).await;
        refuse_cleanly(&mut stream).await;
        return;
    }
    let user = Some(uid.to_string());
    let handle = |pid, line: String| async move {
        let caller = Caller { pid, user };
        sessions.handle(caller, &line).await
    };
    serve_connection(stream, pid, handle).await;
}

/// Closes after the refusal without a reset: a close with unread data makes Linux send a reset, and the client
/// would lose the line. So the service ends its side, then reads what the client sent (for a short time).
async fn refuse_cleanly(stream: &mut UnixStream) {
    let _ = stream.shutdown().await;
    let mut sink = [0u8; 512];
    let _ = tokio::time::timeout(Duration::from_secs(1), stream.read(&mut sink)).await;
}

/// Root and the users on record are let in.
fn admits(uid: u32, users: &[u32]) -> bool {
    uid == 0 || users.contains(&uid)
}

/// The uids in the file `users` of `data`; a line that is not a number is skipped, no file means no users.
fn read_users(data: &Path) -> Vec<u32> {
    let text = std::fs::read_to_string(data.join(USERS_FILE)).unwrap_or_default();
    text.lines().filter_map(|l| l.trim().parse().ok()).collect()
}

async fn stop_on_signal(stop: CancellationToken) {
    use tokio::signal::unix::{signal, SignalKind};
    let Ok(mut term) = signal(SignalKind::terminate()) else {
        return;
    };
    tokio::select! {
        _ = term.recv() => {}
        _ = tokio::signal::ctrl_c() => {}
        _ = stop.cancelled() => return,
    }
    stop.cancel();
}

#[cfg(test)]
#[path = "serve_tests.rs"]
mod tests;
