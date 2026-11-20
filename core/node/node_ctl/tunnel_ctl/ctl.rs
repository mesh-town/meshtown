//! The controller: the status and the state it is kept in.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU16, Ordering};
use std::sync::{Arc, Mutex};

use tokio::sync::watch;

use super::halt::Halt;
use super::links::{HelperLink, Rebind, Route, Session};
use super::orphan::Orphan;
use super::status::TunnelStatus;
use super::wishes::Shared;
use crate::tunnel::elevate::{Elevate, ElevateError, LateRefusal};
use crate::tunnel::HelperArgs;

/// What the controller works with.
pub(crate) struct TunnelCtl<E, L, R, N> {
    pub(super) elevate: Arc<E>,
    pub(super) link: L,
    pub(super) rebind: R,
    pub(super) route: N,
    /// The node's data directory: the token file and the state file live here.
    pub(super) dir: PathBuf,
    /// The node's SOCKS port.
    socks: AtomicU16,
    /// Whether the node's SOCKS proxy is on: the helper forwards to it, so without it there is no tunnel.
    proxy_on: AtomicBool,
    /// `tunnel.apps`: the applications that go into the mesh; empty — all of them. Taken at the node's start.
    apps: Mutex<Vec<String>>,
    pub(super) inner: Mutex<Inner>,
    pub(super) shared: Arc<Shared>,
    /// The status for the readers (the page); every change of it is sent here.
    feed: watch::Sender<TunnelStatus>,
}

pub(super) struct Inner {
    pub(super) status: TunnelStatus,
    pub(super) session: Option<Session>,
    /// Ticks in a row in which the running helper did not answer.
    pub(super) misses: u32,
    /// Ticks in a row in which the state file was there but could not be read.
    pub(super) unreadable: u32,
    /// A start taken back while the helper's start was still going on (see `orphan`).
    pub(super) orphan: Option<Orphan>,
}

impl<E: Elevate + 'static, L: HelperLink, R: Rebind, N: Route> TunnelCtl<E, L, R, N> {
    pub(crate) fn new(
        elevate: Arc<E>,
        link: L,
        rebind: R,
        route: N,
        dir: PathBuf,
        socks: u16,
    ) -> Self {
        let inner = Inner {
            status: TunnelStatus::Off,
            session: None,
            misses: 0,
            unreadable: 0,
            orphan: None,
        };
        let (feed, _) = watch::channel(TunnelStatus::Off);
        Self {
            elevate,
            link,
            rebind,
            route,
            dir,
            socks: AtomicU16::new(socks),
            proxy_on: AtomicBool::new(true),
            apps: Mutex::new(Vec::new()),
            inner: Mutex::new(inner),
            shared: Arc::default(),
            feed,
        }
    }

    pub(super) fn shared(&self) -> Arc<Shared> {
        self.shared.clone()
    }

    /// The newest wish for the tunnel (see `Shared`).
    pub(super) fn wish_is_last(&self) -> bool {
        self.shared.take_is_last()
    }

    pub(super) fn wished(&self) -> bool {
        self.shared.wished()
    }

    pub(crate) fn set_apps(&self, apps: Vec<String>) {
        *self.apps.lock().unwrap_or_else(|e| e.into_inner()) = apps;
    }

    pub(super) fn apps(&self) -> Vec<String> {
        self.apps.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub(crate) fn set_proxy(&self, on: bool) {
        self.proxy_on.store(on, Ordering::SeqCst);
    }

    /// Takes the port the proxy listens on now; `true` when it is another one than before.
    pub(super) fn set_socks(&self, port: u16) -> bool {
        self.socks.swap(port, Ordering::SeqCst) != port
    }

    pub(super) fn socks(&self) -> u16 {
        self.socks.load(Ordering::SeqCst)
    }

    pub(super) fn proxy_on(&self) -> bool {
        self.proxy_on.load(Ordering::SeqCst)
    }

    pub(crate) fn status(&self) -> TunnelStatus {
        self.lock().status.clone()
    }

    /// The status as it changes, for the readers.
    pub(crate) fn subscribe(&self) -> watch::Receiver<TunnelStatus> {
        self.feed.subscribe()
    }

    pub(super) fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(super) fn set(&self, status: TunnelStatus) {
        let mut inner = self.lock();
        self.put(&mut inner, status);
    }

    /// Changes the status under the lock the caller holds and tells the readers.
    pub(super) fn put(&self, inner: &mut Inner, status: TunnelStatus) {
        inner.status = status.clone();
        self.feed.send_replace(status);
    }

    /// Starts the helper off the runtime: the elevation asks the user and may block for a minute.
    pub(super) async fn spawn(&self, args: &HelperArgs) -> Result<LateRefusal, ElevateError> {
        joined(self.spawn_task(args).await)
    }

    /// The start itself, running off the runtime; it cannot be interrupted, only waited for or left to finish.
    pub(super) fn spawn_task(&self, args: &HelperArgs) -> SpawnTask {
        let (elevate, args) = (self.elevate.clone(), args.clone());
        crate::node::output::spawn_blocking(move || elevate.spawn_helper(&args))
    }

    pub(super) fn session(&self) -> Option<Session> {
        self.lock().session.clone()
    }

    /// The tunnel is down for a reason: the helper is stopped, then the node's sockets are plain again and the
    /// status says why. While the stop is not confirmed the binding and the session stay (see `hold`).
    pub(super) async fn fail(&self, why: String) {
        let clean = why.strip_suffix(&format!("; {STILL_UP}")).unwrap_or(&why);
        self.settle(&why, TunnelStatus::Error(clean.to_string()))
            .await;
    }

    /// Stops the helper and acts on the outcome: gone -> sockets plain, `on_gone`; crashed -> sockets plain and
    /// `NeedsRepair` (it left the DNS changed); not confirmed -> `hold`.
    pub(super) async fn settle(&self, why: &str, on_gone: TunnelStatus) {
        let session = self.session();
        let outcome = match session {
            Some(session) => self.halt(&session).await,
            None => Halt::Gone,
        };
        match outcome {
            Halt::Gone => self.unbind(on_gone).await,
            Halt::Crashed => self.unbind(TunnelStatus::NeedsRepair).await,
            Halt::Held => self.hold(why.to_string()),
        }
    }

    /// The tunnel is down: the status is set at once (nothing is left that the user waits for), then the sockets
    /// are plain again, which restarts the slots and may take long.
    /// A wish for "off" that comes while the sockets are being made plain ends the wait for that (the restarts
    /// already asked for go on by themselves), so the status never waits behind the restart.
    pub(super) async fn unbind(&self, status: TunnelStatus) {
        let wished = {
            let mut inner = self.lock();
            inner.session = None;
            self.put(&mut inner, status);
            self.wished()
        };
        match wished {
            true => {
                tokio::select! {
                    biased;
                    _ = self.rebind.rebind(None) => {}
                    _ = self.shared.wish_off() => {}
                }
            }
            false => {
                let _ = self.rebind.rebind(None).await;
            }
        }
    }

    /// The helper may still hold the tunnel: the node's sockets stay bound to the physical interface (plain ones
    /// would loop into the tunnel), the session is kept for another stop.
    pub(super) fn hold(&self, why: String) {
        let text = match why.ends_with(STILL_UP) {
            true => why,
            false => format!("{why}; {STILL_UP}"),
        };
        self.set(TunnelStatus::Error(text));
    }
}

/// A helper start running off the runtime.
pub(super) type SpawnTask = tokio::task::JoinHandle<Result<LateRefusal, ElevateError>>;

/// The outcome of a start task: a task that died is an OS error.
pub(super) fn joined(
    done: Result<Result<LateRefusal, ElevateError>, tokio::task::JoinError>,
) -> Result<LateRefusal, ElevateError> {
    done.map_err(|e| ElevateError::Os(std::io::Error::other(e.to_string())))?
}

/// Why the tunnel is refused or stopped while the local proxy is off.
pub(super) const PROXY_OFF: &str = "the local proxy (socks) is off — turn it on to use the tunnel";

const STILL_UP: &str = "the helper may still hold the tunnel";
