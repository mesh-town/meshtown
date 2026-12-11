//! "Off" while the slots restart: the taken-back start is looked at meanwhile.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc as std_mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::actor::{actor, TunnelHandle};
use super::fakes::{running, temp_dir, FakeLink, FakeRoute, Log, StuckRebind};
use super::orphan_tests::until;
use super::{TunnelCtl, TunnelStatus};
use crate::tunnel::elevate::{Elevate, ElevateError, LateRefusal};
use crate::tunnel::HelperArgs;

/// A start that blocks until released and then returns a late refusal with a counted cancel.
struct Held {
    rx: Mutex<std_mpsc::Receiver<()>>,
    calls: Arc<AtomicUsize>,
    cancels: Arc<AtomicUsize>,
    cancel_works: bool,
}

impl Elevate for Held {
    fn spawn_helper(&self, _: &HelperArgs) -> Result<LateRefusal, ElevateError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        let released = self
            .rx
            .lock()
            .unwrap()
            .recv_timeout(Duration::from_secs(10));
        released.map_err(|_| ElevateError::Os(std::io::Error::other("never released")))?;
        let (cancels, works) = (self.cancels.clone(), self.cancel_works);
        Ok(LateRefusal::none().with_cancel(move || {
            cancels.fetch_add(1, Ordering::SeqCst);
            works
        }))
    }
}

struct Rig {
    ctl: Arc<TunnelCtl<Held, FakeLink, StuckRebind, FakeRoute>>,
    handle: TunnelHandle,
    release: std_mpsc::Sender<()>,
    calls: Arc<AtomicUsize>,
    cancels: Arc<AtomicUsize>,
    plain_calls: Arc<AtomicUsize>,
    dir: std::path::PathBuf,
    link: FakeLink,
    log: Log,
}

fn rig(name: &str, cancel_works: bool) -> Rig {
    let (release, rx) = std_mpsc::channel();
    let (calls, cancels) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    let plain_calls = Arc::new(AtomicUsize::new(0));
    let held = Held {
        rx: Mutex::new(rx),
        calls: calls.clone(),
        cancels: cancels.clone(),
        cancel_works,
    };
    let log = Log::default();
    let link = FakeLink {
        current: Arc::new(Mutex::new(None)),
        reloaded: Arc::new(Mutex::new(Some(running("en0")))),
        queued: Arc::default(),
        stop_fails: Arc::default(),
        release_fails: Arc::default(),
        hold_fails: Arc::default(),
        answers: Arc::default(),
        installed: Arc::new(std::sync::atomic::AtomicBool::new(true)),
        log: log.clone(),
    };
    let rebind = StuckRebind {
        plain_calls: plain_calls.clone(),
    };
    let route = FakeRoute::new(Ok("en0".into()));
    let dir = temp_dir(name);
    let ctl = TunnelCtl::new(
        Arc::new(held),
        link.clone(),
        rebind,
        route,
        dir.clone(),
        1080,
    );
    let ctl = Arc::new(ctl);
    let (handle, run) = actor(ctl.clone(), false);
    crate::node::output::spawn(run);
    Rig {
        ctl,
        handle,
        release,
        calls,
        cancels,
        plain_calls,
        dir,
        link,
        log,
    }
}

/// On, then off while the start blocks; the restart to plain sockets is under way and does not end.
async fn off_while_slots_restart(r: &Rig) {
    r.handle.wish(true);
    until(|| r.calls.load(Ordering::SeqCst) > 0).await;
    r.handle.wish(false);
    until(|| r.plain_calls.load(Ordering::SeqCst) == 1).await;
    assert_eq!(r.ctl.status(), TunnelStatus::Off);
}

#[tokio::test]
async fn off_cancels_the_window_while_slots_restart() {
    let r = rig("off-cancels-window", true);
    off_while_slots_restart(&r).await;
    let begun = Instant::now();
    r.release.send(()).unwrap();
    until(|| r.cancels.load(Ordering::SeqCst) == 1).await;
    until(|| !r.ctl.has_orphan()).await;
    assert!(begun.elapsed() < Duration::from_secs(2));
    assert_eq!(r.plain_calls.load(Ordering::SeqCst), 1);
    assert_eq!(r.ctl.status(), TunnelStatus::Off);
}

#[tokio::test]
async fn off_stops_a_late_helper_while_slots_restart() {
    let r = rig("off-stops-late", false);
    off_while_slots_restart(&r).await;
    *r.link.current.lock().unwrap() = Some(running("en0"));
    let begun = Instant::now();
    r.release.send(()).unwrap();
    until(|| r.log.lock().unwrap().contains(&"stop".to_string())).await;
    assert!(begun.elapsed() < Duration::from_secs(3));
    until(|| !r.ctl.has_orphan()).await;
    assert_eq!(r.plain_calls.load(Ordering::SeqCst), 1);
    assert_eq!(r.ctl.status(), TunnelStatus::Off);
}

#[tokio::test]
async fn off_without_orphan_unbinds_as_before() {
    let r = rig("off-no-orphan", true);
    let (ctl, done) = (r.ctl.clone(), Arc::new(AtomicBool::new(false)));
    let flag = done.clone();
    crate::node::output::spawn(async move {
        ctl.unbind_reaping(TunnelStatus::Off).await;
        flag.store(true, Ordering::SeqCst);
    });
    until(|| r.plain_calls.load(Ordering::SeqCst) == 1).await;
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert!(!done.load(Ordering::SeqCst), "waits for the restart to end");
    assert_eq!(r.plain_calls.load(Ordering::SeqCst), 1);
}

/// The helper's state file, written with a live pid (this process) as the helper does first thing.
fn write_live_state(dir: &std::path::Path) {
    let state = crate::tunnel::state::TunnelState {
        pid: std::process::id(),
        iface: "en0".into(),
        dns: crate::tunnel::state::DnsBackup::None,
        started: crate::tunnel::state::now_secs(),
    };
    crate::tunnel::state::write(&crate::tunnel::launch::state_path(dir), &state).unwrap();
}

fn stop_sent(r: &Rig) -> bool {
    r.log.lock().unwrap().contains(&"stop".to_string())
}

#[tokio::test]
async fn off_stops_a_helper_that_wrote_its_state_while_slots_restart() {
    let r = rig("off-state-written", false);
    r.handle.wish(true);
    until(|| r.calls.load(Ordering::SeqCst) > 0).await;
    write_live_state(&r.dir);
    r.handle.wish(false);
    until(|| r.plain_calls.load(Ordering::SeqCst) == 1).await;
    assert_eq!(r.ctl.status(), TunnelStatus::Off);
    *r.link.current.lock().unwrap() = Some(running("en0"));
    let begun = Instant::now();
    r.release.send(()).unwrap();
    until(|| stop_sent(&r)).await;
    assert!(begun.elapsed() < Duration::from_secs(3));
    assert_eq!(r.plain_calls.load(Ordering::SeqCst), 1);
    assert_eq!(r.ctl.status(), TunnelStatus::Off);
}

#[tokio::test]
async fn off_after_on_stops_through_disable_and_unbinds_once() {
    let r = rig("off-state-settles", true);
    *r.link.current.lock().unwrap() = Some(running("en0"));
    write_live_state(&r.dir);
    r.release.send(()).unwrap();
    r.handle.wish(true);
    until(|| matches!(r.ctl.status(), TunnelStatus::On { .. })).await;
    assert!(!r.ctl.has_orphan());
    r.handle.wish(false);
    until(|| stop_sent(&r)).await;
    let _ = std::fs::remove_file(crate::tunnel::launch::state_path(&r.dir));
    until(|| r.plain_calls.load(Ordering::SeqCst) == 1).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(r.plain_calls.load(Ordering::SeqCst), 1);
}

fn starting() -> crate::tunnel::client::Reply {
    let mut reply = running("en0");
    reply.state = "starting".into();
    reply
}

/// The start returned (the cancel failed), the helper has not said `running` yet, its state file is there.
#[tokio::test]
async fn off_during_wait_running_with_state_settles_at_once() {
    let r = rig("off-wait-running", false);
    *r.link.current.lock().unwrap() = Some(running("en0"));
    r.link
        .queued
        .lock()
        .unwrap()
        .extend((0..8).map(|_| starting()));
    r.handle.wish(true);
    until(|| r.calls.load(Ordering::SeqCst) > 0).await;
    r.release.send(()).unwrap();
    until(|| {
        r.log.lock().unwrap().contains(&"status".to_string())
            || r.link.queued.lock().unwrap().len() < 8
    })
    .await;
    write_live_state(&r.dir);
    let begun = Instant::now();
    r.handle.wish(false);
    until(|| stop_sent(&r)).await;
    assert!(begun.elapsed() < Duration::from_secs(1));
    assert!(!r.ctl.has_orphan());
    let _ = std::fs::remove_file(crate::tunnel::launch::state_path(&r.dir));
    until(|| r.ctl.status() == TunnelStatus::Off).await;
}
