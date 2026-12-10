//! The apps are closed from the first step of a start: the status already says so when the service is asked.

use std::sync::{Arc, Mutex};

use tokio::sync::watch;

use super::fakes::{running, temp_dir, FakeLink, FakeRebind, FakeRoute, Log, LoggedElevate, Rig};
use super::links::Rebind;
use super::{TunnelCtl, TunnelStatus};
use crate::tunnel::elevate::{Elevate, ElevateError, FakeElevate, LateRefusal};
use crate::tunnel::HelperArgs;

type Seen = Arc<Mutex<Option<watch::Receiver<TunnelStatus>>>>;

/// Writes `<what>:closed` or `<what>:open` into the log, from the status as it is at that call.
fn note(seen: &Seen, log: &Log, what: &str) {
    let closed = seen
        .lock()
        .unwrap()
        .as_ref()
        .is_some_and(|rx| rx.borrow().closes_apps());
    let word = if closed { "closed" } else { "open" };
    log.lock().unwrap().push(format!("{what}:{word}"));
}

struct WatchedElevate {
    inner: LoggedElevate,
    seen: Seen,
}

impl Elevate for WatchedElevate {
    fn spawn_helper(&self, args: &HelperArgs) -> Result<LateRefusal, ElevateError> {
        note(&self.seen, &self.inner.log, "spawn");
        self.inner.spawn_helper(args)
    }

    fn restores(&self) -> bool {
        self.inner.restores()
    }
}

struct WatchedRebind {
    inner: FakeRebind,
    seen: Seen,
}

impl Rebind for WatchedRebind {
    async fn rebind(&self, iface: Option<&str>) -> bool {
        if iface.is_some() {
            note(&self.seen, &self.inner.0, "rebind");
        }
        self.inner.rebind(iface).await
    }
}

/// The start puts `Starting` before the node's sockets are rebound and before the service is asked.
#[tokio::test(start_paused = true)]
async fn closes_before_service_is_asked() {
    let log = Log::default();
    let seen = Seen::default();
    let dir = temp_dir("closing");
    let link = FakeLink {
        current: Arc::new(Mutex::new(Some(running("en0")))),
        reloaded: Arc::new(Mutex::new(Some(running("en0")))),
        queued: Arc::default(),
        stop_fails: Arc::default(),
        release_fails: Arc::default(),
        hold_fails: Arc::default(),
        answers: Arc::default(),
        log: log.clone(),
    };
    let elevate = WatchedElevate {
        inner: LoggedElevate {
            inner: Arc::new(FakeElevate::default()),
            log: log.clone(),
            state: crate::tunnel::launch::state_path(&dir),
            restores: Arc::default(),
        },
        seen: seen.clone(),
    };
    let rebind = WatchedRebind {
        inner: FakeRebind(log.clone()),
        seen: seen.clone(),
    };
    let ctl = TunnelCtl::new(
        Arc::new(elevate),
        link,
        rebind,
        FakeRoute::new(Ok("en0".into())),
        dir,
        1080,
    );
    *seen.lock().unwrap() = Some(ctl.subscribe());

    ctl.enable().await;

    let log = log.lock().unwrap();
    assert!(log.contains(&"spawn:closed".to_string()), "{log:?}");
    assert!(log.contains(&"rebind:closed".to_string()), "{log:?}");
    assert!(!log.iter().any(|e| e.ends_with(":open")), "{log:?}");
}

/// A service that says `failed` leaves the apps open: the status is `Error`.
#[tokio::test(start_paused = true)]
async fn failed_start_opens() {
    let rig = Rig::new("closing-failed", FakeElevate::default(), Ok("en0".into()));
    *rig.link.current.lock().unwrap() = Some(crate::tunnel::client::Reply {
        state: "failed".into(),
        iface: String::new(),
        reason: "no adapter".into(),
        proto: 0,
    });

    rig.ctl.enable().await;

    assert!(matches!(rig.ctl.status(), TunnelStatus::Error(_)));
    assert!(!rig.ctl.status().closes_apps());
}

/// Turning the tunnel off after it was on opens the apps.
#[tokio::test(start_paused = true)]
async fn off_opens() {
    let rig = Rig::new("closing-off", FakeElevate::default(), Ok("en0".into()));
    rig.ctl.enable().await;
    assert!(rig.ctl.status().closes_apps());

    rig.ctl.disable().await;

    assert_eq!(rig.ctl.status(), TunnelStatus::Off);
    assert!(!rig.ctl.status().closes_apps());
}
