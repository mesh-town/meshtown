//! The service loop on macOS and Linux: the socket, who is let in, the connections, the signals.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use anyhow::Context;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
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

/// How many connections may be open at once: of root and the users on record, and of all others.
const USER_PLACES: usize = 64;
const OTHER_PLACES: usize = 8;

/// The places for open connections. The two sets are apart: strangers cannot take the places of users.
#[derive(Clone)]
struct Places {
    users: Arc<Semaphore>,
    others: Arc<Semaphore>,
}

impl Places {
    fn new(users: usize, others: usize) -> Self {
        Self {
            users: Arc::new(Semaphore::new(users)),
            others: Arc::new(Semaphore::new(others)),
        }
    }

    /// A place from the set of the client, free again when dropped; `None` when the set is full.
    fn take(&self, admitted: bool) -> Option<OwnedSemaphorePermit> {
        let set = if admitted { &self.users } else { &self.others };
        set.clone().try_acquire_owned().ok()
    }
}

impl Default for Places {
    fn default() -> Self {
        Self::new(USER_PLACES, OTHER_PLACES)
    }
}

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
        Places::default(),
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
    places: Places,
) {
    loop {
        let accepted = tokio::select! {
            _ = stop.cancelled() => return,
            accepted = listener.accept() => accepted,
        };
        match accepted {
            Ok((stream, _)) => take_in(stream, &data, &sessions, peer, &places),
            Err(e) => {
                tracing::warn!("the connection failed: {e}");
                tokio::time::sleep(std::time::Duration::from_millis(200)).await;
            }
        }
    }
}

/// Serves a new connection on a task of its own, if there is a place for it; otherwise closes it at once,
/// with no answer. The users are read here, once for the connection.
fn take_in<R: Runner>(
    stream: UnixStream,
    data: &Path,
    sessions: &Arc<Sessions<R>>,
    peer: Peer,
    places: &Places,
) {
    let Some((uid, pid)) = peer(&stream) else {
        return;
    };
    let admitted = admits(uid, &read_users(data));
    let Some(place) = places.take(admitted) else {
        return;
    };
    let sessions = sessions.clone();
    crate::node::output::spawn(async move {
        let caller = Caller {
            pid,
            user: Some(uid.to_string()),
        };
        serve(stream, sessions, caller, admitted).await;
        drop(place);
    });
}

/// One connection: a user who is let in is served, any other is told so.
async fn serve<R: Runner>(
    mut stream: UnixStream,
    sessions: Arc<Sessions<R>>,
    caller: Caller,
    admitted: bool,
) {
    if !admitted {
        let line = format!("{}\n", error_line(NOT_ALLOWED));
        let _ = stream.write_all(line.as_bytes()).await;
        refuse_cleanly(&mut stream).await;
        return;
    }
    let pid = caller.pid;
    let handle = |_, line: String| async move { sessions.handle(caller, &line).await };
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
