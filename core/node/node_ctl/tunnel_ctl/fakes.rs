//! Stand-ins for the controller's links; every call lands in one shared log, so tests can check the order.

#![cfg(test)]

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use super::links::{HelperLink, Rebind, Route, Session};
use super::TunnelCtl;
use crate::tunnel::client::Reply;
use crate::tunnel::elevate::{Elevate, FakeElevate, LateRefusal};
use crate::tunnel::guard::GuardError;
use crate::tunnel::HelperArgs;

pub(super) type Log = Arc<Mutex<Vec<String>>>;

pub(super) fn running(iface: &str) -> Reply {
    Reply {
        state: "running".into(),
        iface: iface.into(),
        reason: String::new(),
        proto: 0,
    }
}

/// A directory of this test and process, empty.
pub(super) fn temp_dir(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("meshtown-tunnel-ctl-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// `FakeElevate` that writes `spawn` into the log; a `--restore` start removes the state file while `restores`
/// is set (what the real restore does).
#[derive(Clone)]
pub(super) struct LoggedElevate {
    pub(super) inner: Arc<FakeElevate>,
    pub(super) log: Log,
    pub(super) state: PathBuf,
    pub(super) restores: Arc<AtomicBool>,
}

impl Elevate for LoggedElevate {
    fn spawn_helper(
        &self,
        args: &HelperArgs,
    ) -> Result<LateRefusal, crate::tunnel::elevate::ElevateError> {
        self.log.lock().unwrap().push("spawn".into());
        let restoring = args.argv().contains(&"--restore".to_string());
        if restoring && self.restores.load(Ordering::SeqCst) {
            let _ = std::fs::remove_file(&self.state);
        }
        self.inner.spawn_helper(args)
    }

    fn restores(&self) -> bool {
        self.inner.restores()
    }
}

/// The helper's channel: `status` answers the queued replies first, then `current` (`None` is no answer);
/// `reload` answers `reloaded` (`en0` unless set); `stop` fails while `stop_fails` is set.
#[derive(Clone)]
pub(super) struct FakeLink {
    pub(super) current: Arc<Mutex<Option<Reply>>>,
    pub(super) reloaded: Arc<Mutex<Option<Reply>>>,
    pub(super) queued: Arc<Mutex<VecDeque<Reply>>>,
    pub(super) stop_fails: Arc<AtomicBool>,
    pub(super) release_fails: Arc<AtomicBool>,
    /// What `hold` fails with (`None`: it succeeds).
    pub(super) hold_fails: Arc<Mutex<Option<String>>>,
    /// Whether the service answers with no session (`false` until a test sets it).
    pub(super) answers: Arc<AtomicBool>,
    /// Whether the service is on the machine (`true` by default).
    pub(super) installed: Arc<AtomicBool>,
    pub(super) log: Log,
}

impl FakeLink {
    fn answer(&self, word: &str, from: &Mutex<Option<Reply>>) -> anyhow::Result<Reply> {
        self.log.lock().unwrap().push(word.into());
        from.lock()
            .unwrap()
            .clone()
            .ok_or_else(|| anyhow::anyhow!("no answer"))
    }
}

impl HelperLink for FakeLink {
    async fn status(&self, _: &Session) -> anyhow::Result<Reply> {
        let next = self.queued.lock().unwrap().pop_front();
        match next {
            Some(reply) => Ok(reply),
            None => self.answer("status", &self.current),
        }
    }

    async fn stop(&self, _: &Session) -> anyhow::Result<Reply> {
        let sent = self.answer("stop", &self.current);
        match self.stop_fails.load(Ordering::SeqCst) {
            true => Err(anyhow::anyhow!("no answer to stop")),
            false => sent,
        }
    }

    async fn reload(&self, _: &Session) -> anyhow::Result<Reply> {
        self.answer("reload", &self.reloaded)
    }

    async fn hold(&self, apps: &[String], hold: bool) -> anyhow::Result<Reply> {
        self.log
            .lock()
            .unwrap()
            .push(format!("hold:{}:{hold}", apps.join(",")));
        match self.hold_fails.lock().unwrap().clone() {
            Some(why) => Err(anyhow::anyhow!(why)),
            None => Ok(running("en0")),
        }
    }

    async fn answers(&self) -> bool {
        self.answers.load(Ordering::SeqCst)
    }

    async fn installed(&self) -> bool {
        self.installed.load(Ordering::SeqCst)
    }

    async fn release(&self, _: &Session) -> anyhow::Result<Reply> {
        self.log.lock().unwrap().push("release".into());
        match self.release_fails.load(Ordering::SeqCst) {
            true => Err(anyhow::anyhow!("the helper refused: \"no way\"")),
            false => Ok(running("en0")),
        }
    }
}

#[derive(Clone)]
pub(super) struct FakeRebind(pub(super) Log);

/// A rebinding that never takes.
#[derive(Clone)]
pub(super) struct RefusedRebind;

impl Rebind for RefusedRebind {
    async fn rebind(&self, _: Option<&str>) -> bool {
        false
    }
}

impl Rebind for FakeRebind {
    async fn rebind(&self, iface: Option<&str>) -> bool {
        self.0
            .lock()
            .unwrap()
            .push(format!("rebind:{}", iface.unwrap_or("none")));
        true
    }
}

/// A rebinding whose restart to plain sockets (`None`) never ends; the calls of it are counted.
#[derive(Clone)]
pub(super) struct StuckRebind {
    pub(super) plain_calls: Arc<std::sync::atomic::AtomicUsize>,
}

impl Rebind for StuckRebind {
    async fn rebind(&self, iface: Option<&str>) -> bool {
        if iface.is_some() {
            return true;
        }
        self.plain_calls
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        std::future::pending().await
    }
}

/// A rebinding that, like a restarted slot, tells the tunnel what the proxy became (`port`) a moment after it
/// is bound; the handle to tell through is set once the actor exists.
#[derive(Clone)]
pub(super) struct TellingRebind {
    pub(super) log: Log,
    pub(super) port: u16,
    /// What the proxy says after the restart.
    pub(super) on: bool,
    pub(super) handle: Arc<std::sync::OnceLock<super::TunnelHandle>>,
}

impl Rebind for TellingRebind {
    async fn rebind(&self, iface: Option<&str>) -> bool {
        let said = format!("rebind:{}", iface.unwrap_or("none"));
        self.log.lock().unwrap().push(said);
        let (handle, port, on) = (self.handle.get().cloned(), self.port, self.on);
        if let (Some(handle), Some(_)) = (handle, iface) {
            crate::node::output::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                handle.proxy(on, port);
            });
        }
        true
    }
}

/// The route lookup: `route` is the answer (an `Err` names another tunnel); while `gone` is set there is no
/// default route at all.
pub(super) struct FakeRoute {
    route: Result<String, String>,
    pub(super) gone: Arc<AtomicBool>,
    /// Set once the other tunnel is gone: the lookup then answers `en0`.
    pub(super) other_gone: Arc<AtomicBool>,
}

impl FakeRoute {
    pub(super) fn new(route: Result<String, String>) -> Self {
        let gone = Arc::default();
        let other_gone = Arc::default();
        Self {
            route,
            gone,
            other_gone,
        }
    }
}

impl Route for FakeRoute {
    async fn physical_iface(&self) -> Result<String, GuardError> {
        if self.gone.load(Ordering::SeqCst) {
            return Err(GuardError::NoRoute);
        }
        if self.other_gone.load(Ordering::SeqCst) {
            return Ok("en0".into());
        }
        match &self.route {
            Ok(name) => Ok(name.clone()),
            Err(tunnel) => Err(GuardError::OtherTunnel(tunnel.clone())),
        }
    }
}

/// A controller on stand-ins, with the handles to them.
pub(super) struct Rig {
    pub(super) ctl: TunnelCtl<LoggedElevate, FakeLink, FakeRebind, FakeRoute>,
    pub(super) elevate: Arc<FakeElevate>,
    pub(super) link: FakeLink,
    pub(super) log: Log,
    pub(super) dir: PathBuf,
    pub(super) restores: Arc<AtomicBool>,
    /// Set while the default route is missing.
    pub(super) no_route: Arc<AtomicBool>,
    /// Set once the tunnel that held the default route is gone.
    pub(super) other_gone: Arc<AtomicBool>,
}

impl Rig {
    /// The helper answers `running` on `en0`; the default route is `en0`.
    pub(super) fn new(name: &str, elevate: FakeElevate, route: Result<String, String>) -> Self {
        let log = Log::default();
        let elevate = Arc::new(elevate);
        let link = FakeLink {
            current: Arc::new(Mutex::new(Some(running("en0")))),
            reloaded: Arc::new(Mutex::new(Some(running("en0")))),
            queued: Arc::default(),
            stop_fails: Arc::default(),
            release_fails: Arc::default(),
            hold_fails: Arc::default(),
            answers: Arc::default(),
            installed: Arc::new(AtomicBool::new(true)),
            log: log.clone(),
        };
        let dir = temp_dir(name);
        let restores = Arc::new(AtomicBool::new(true));
        let logged = LoggedElevate {
            inner: elevate.clone(),
            log: log.clone(),
            state: crate::tunnel::launch::state_path(&dir),
            restores: restores.clone(),
        };
        let route = FakeRoute::new(route);
        let no_route = route.gone.clone();
        let other_gone = route.other_gone.clone();
        let ctl = TunnelCtl::new(
            Arc::new(logged),
            link.clone(),
            FakeRebind(log.clone()),
            route,
            dir.clone(),
            1080,
        );
        Self {
            ctl,
            elevate,
            link,
            log,
            dir,
            restores,
            no_route,
            other_gone,
        }
    }

    pub(super) fn events(&self) -> Vec<String> {
        self.log
            .lock()
            .unwrap()
            .iter()
            .filter(|e| *e != "status")
            .cloned()
            .collect()
    }
}

/// A control whose restart to plain sockets never ends; the log is the one of the fake service.
pub(super) fn stuck_ctl(
    name: &str,
) -> (
    TunnelCtl<LoggedElevate, FakeLink, StuckRebind, FakeRoute>,
    Log,
) {
    let rebind = StuckRebind {
        plain_calls: Arc::default(),
    };
    ctl_with(name, rebind)
}

fn ctl_with<R: Rebind>(
    name: &str,
    rebind: R,
) -> (TunnelCtl<LoggedElevate, FakeLink, R, FakeRoute>, Log) {
    let log = Log::default();
    let link = FakeLink {
        current: Arc::new(Mutex::new(Some(running("en0")))),
        reloaded: Arc::new(Mutex::new(Some(running("en0")))),
        queued: Arc::default(),
        stop_fails: Arc::default(),
        release_fails: Arc::default(),
        hold_fails: Arc::default(),
        answers: Arc::default(),
        installed: Arc::new(AtomicBool::new(true)),
        log: log.clone(),
    };
    let dir = temp_dir(name);
    let logged = LoggedElevate {
        inner: Arc::new(FakeElevate::default()),
        log: log.clone(),
        state: crate::tunnel::launch::state_path(&dir),
        restores: Arc::new(AtomicBool::new(true)),
    };
    let route = FakeRoute::new(Ok("en0".into()));
    let ctl = TunnelCtl::new(Arc::new(logged), link, rebind, route, dir, 1080);
    (ctl, log)
}

/// A rebinding whose restart to plain sockets (`None`) waits until `gate` is opened.
#[derive(Clone)]
pub(super) struct GatedRebind {
    pub(super) gate: Arc<tokio::sync::Notify>,
}

impl Rebind for GatedRebind {
    async fn rebind(&self, iface: Option<&str>) -> bool {
        if iface.is_none() {
            self.gate.notified().await;
        }
        true
    }
}

/// A control whose restart to plain sockets ends only when the returned gate is opened.
pub(super) fn gated_ctl(
    name: &str,
) -> (
    TunnelCtl<LoggedElevate, FakeLink, GatedRebind, FakeRoute>,
    Arc<tokio::sync::Notify>,
) {
    let gate = Arc::new(tokio::sync::Notify::new());
    let rebind = GatedRebind { gate: gate.clone() };
    (ctl_with(name, rebind).0, gate)
}
