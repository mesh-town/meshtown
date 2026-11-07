//! Stand-ins for the controller's links; every call lands in one shared log, so tests can check the order.

#![cfg(test)]

use std::path::PathBuf;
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

/// `FakeElevate` that writes `spawn` into the log.
#[derive(Clone)]
pub(super) struct LoggedElevate {
    pub(super) inner: Arc<FakeElevate>,
    pub(super) log: Log,
}

impl Elevate for LoggedElevate {
    fn spawn_helper(
        &self,
        args: &HelperArgs,
    ) -> Result<LateRefusal, crate::tunnel::elevate::ElevateError> {
        self.log.lock().unwrap().push("spawn".into());
        self.inner.spawn_helper(args)
    }
}

/// The helper's channel: `current` is what `status` answers (`None` is no answer), `reload` answers `reloaded`.
#[derive(Clone)]
pub(super) struct FakeLink {
    pub(super) current: Arc<Mutex<Option<Reply>>>,
    pub(super) reloaded: Arc<Mutex<Option<Reply>>>,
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
        self.answer("status", &self.current)
    }

    async fn stop(&self, _: &Session) -> anyhow::Result<Reply> {
        self.answer("stop", &self.current)
    }

    async fn reload(&self, _: &Session) -> anyhow::Result<Reply> {
        self.answer("reload", &self.reloaded)
    }
}

#[derive(Clone)]
pub(super) struct FakeRebind(pub(super) Log);

impl Rebind for FakeRebind {
    async fn rebind(&self, iface: Option<&str>) {
        self.0
            .lock()
            .unwrap()
            .push(format!("rebind:{}", iface.unwrap_or("none")));
    }
}

pub(super) struct FakeRoute(pub(super) Result<String, String>);

impl Route for FakeRoute {
    async fn physical_iface(&self) -> Result<String, GuardError> {
        match &self.0 {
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
}

impl Rig {
    /// The helper answers `running` on `en0`; the default route is `en0`.
    pub(super) fn new(name: &str, elevate: FakeElevate, route: Result<String, String>) -> Self {
        let log = Log::default();
        let elevate = Arc::new(elevate);
        let link = FakeLink {
            current: Arc::new(Mutex::new(Some(running("en0")))),
            reloaded: Arc::new(Mutex::new(None)),
            log: log.clone(),
        };
        let dir = temp_dir(name);
        let logged = LoggedElevate {
            inner: elevate.clone(),
            log: log.clone(),
        };
        let ctl = TunnelCtl::new(
            logged,
            link.clone(),
            FakeRebind(log.clone()),
            FakeRoute(route),
            dir.clone(),
            1080,
        );
        Self {
            ctl,
            elevate,
            link,
            log,
            dir,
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
