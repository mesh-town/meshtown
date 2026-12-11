use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc as std_mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::actor::{actor, TunnelHandle};
use super::fakes::{running, temp_dir, FakeLink, FakeRebind, FakeRoute, Log, Rig};
use super::links::Rebind;
use super::{TunnelCtl, TunnelStatus};
use crate::tunnel::elevate::{Elevate, ElevateError, FakeElevate, LateRefusal};
use crate::tunnel::{launch, HelperArgs};

/// Blocks in `spawn_helper` until released: a start that waits for the password window; `refuse`: the answer is
/// then a refusal.
pub(super) struct Gate {
    rx: Mutex<std_mpsc::Receiver<()>>,
    calls: Arc<AtomicUsize>,
    refuse: bool,
    /// Counts the cancels of the returned `LateRefusal`; without it the start cannot be taken back.
    cancels: Option<Arc<AtomicUsize>>,
    /// The cancel counts but does not succeed (the helper already runs as root).
    cancel_fails: bool,
    /// Counts the calls of `cancel_prompt`.
    pub(super) prompts: Arc<AtomicUsize>,
}

impl Elevate for Gate {
    fn cancel_prompt(&self) -> bool {
        self.prompts.fetch_add(1, Ordering::SeqCst);
        true
    }

    fn spawn_helper(&self, _: &HelperArgs) -> Result<LateRefusal, ElevateError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        let released = self.rx.lock().unwrap().recv_timeout(Duration::from_secs(5));
        released.map_err(|_| ElevateError::Os(std::io::Error::other("never released")))?;
        match self.refuse {
            true => Err(ElevateError::Refused),
            false => Ok(self.late()),
        }
    }
}

impl Gate {
    fn late(&self) -> LateRefusal {
        let Some(cancels) = self.cancels.clone() else {
            return LateRefusal::none();
        };
        let works = !self.cancel_fails;
        LateRefusal::none().with_cancel(move || {
            cancels.fetch_add(1, Ordering::SeqCst);
            works
        })
    }
}

/// Returns at once with a late refusal that cannot be cancelled (as where the answer comes within the start).
pub(super) struct Immediate(Arc<AtomicUsize>);

impl Elevate for Immediate {
    fn spawn_helper(&self, _: &HelperArgs) -> Result<LateRefusal, ElevateError> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Ok(LateRefusal::none())
    }
}

/// A controller with its actor running, on stand-ins; `calls` counts the starts of the helper.
pub(super) struct Blocked<E: Elevate + 'static> {
    pub(super) ctl: Arc<TunnelCtl<E, FakeLink, FakeRebind, FakeRoute>>,
    pub(super) handle: TunnelHandle,
    pub(super) release: std_mpsc::Sender<()>,
    pub(super) calls: Arc<AtomicUsize>,
    pub(super) link: FakeLink,
    pub(super) log: Log,
    pub(super) dir: PathBuf,
}

pub(super) fn blocked(name: &str) -> Blocked<Gate> {
    gated(name, false)
}

pub(super) fn gated(name: &str, refuse: bool) -> Blocked<Gate> {
    gate_with(name, refuse, None, false)
}

/// Like `gated` (the start is answered with success), the returned start can be cancelled; the counter counts it.
pub(super) fn gated_cancellable(name: &str) -> (Blocked<Gate>, Arc<AtomicUsize>) {
    let cancels = Arc::new(AtomicUsize::new(0));
    (
        gate_with(name, false, Some(cancels.clone()), false),
        cancels,
    )
}

/// Like `gated_cancellable`, but the cancel does not succeed.
pub(super) fn gated_failing_cancel(name: &str) -> (Blocked<Gate>, Arc<AtomicUsize>) {
    let cancels = Arc::new(AtomicUsize::new(0));
    (gate_with(name, false, Some(cancels.clone()), true), cancels)
}

fn gate_with(
    name: &str,
    refuse: bool,
    cancels: Option<Arc<AtomicUsize>>,
    cancel_fails: bool,
) -> Blocked<Gate> {
    let (release, rx) = std_mpsc::channel();
    let calls = Arc::new(AtomicUsize::new(0));
    let gate = Gate {
        rx: Mutex::new(rx),
        calls: calls.clone(),
        refuse,
        cancels,
        cancel_fails,
        prompts: Arc::default(),
    };
    harness(name, gate, release, calls)
}

/// The start returns at once; the helper's answers to `status` are silent until the test says so.
pub(super) fn immediate(name: &str) -> Blocked<Immediate> {
    let calls = Arc::new(AtomicUsize::new(0));
    let b = harness(name, Immediate(calls.clone()), std_mpsc::channel().0, calls);
    *b.link.current.lock().unwrap() = None;
    b
}

fn harness<E: Elevate + 'static>(
    name: &str,
    elevate: E,
    release: std_mpsc::Sender<()>,
    calls: Arc<AtomicUsize>,
) -> Blocked<E> {
    let log = Log::default();
    let link = FakeLink {
        current: Arc::new(Mutex::new(Some(running("en0")))),
        reloaded: Arc::new(Mutex::new(Some(running("en0")))),
        queued: Arc::default(),
        stop_fails: Arc::default(),
        release_fails: Arc::default(),
        hold_fails: Arc::default(),
        answers: Arc::default(),
        installed: Arc::new(std::sync::atomic::AtomicBool::new(true)),
        log: log.clone(),
    };
    let dir = temp_dir(name);
    let route = FakeRoute::new(Ok("en0".into()));
    let rebind = FakeRebind(log.clone());
    let ctl = TunnelCtl::new(
        Arc::new(elevate),
        link.clone(),
        rebind,
        route,
        dir.clone(),
        1080,
    );
    let ctl = Arc::new(ctl);
    let (handle, run) = actor(ctl.clone(), false);
    crate::node::output::spawn(run);
    Blocked {
        ctl,
        handle,
        release,
        calls,
        link,
        log,
        dir,
    }
}

/// Waits (real time, the gate blocks a real thread) until `done` holds, for at most ten seconds.
pub(super) async fn until(done: impl Fn() -> bool) {
    for _ in 0..1000 {
        if done() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the condition did not come");
}

pub(super) async fn click_on_and_wait_for_prompt(b: &Blocked<Gate>) {
    b.handle.wish(true);
    until(|| b.calls.load(Ordering::SeqCst) > 0).await;
}

#[tokio::test]
async fn off_while_spawn_blocks_is_off_at_once() {
    let b = blocked("off-while-spawn");
    click_on_and_wait_for_prompt(&b).await;
    assert_eq!(b.ctl.status(), TunnelStatus::Starting);
    b.handle.wish(false);
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(b.ctl.status(), TunnelStatus::Off);
}

#[tokio::test]
async fn token_removed_on_withdraw() {
    let b = blocked("token-withdraw");
    click_on_and_wait_for_prompt(&b).await;
    assert!(b.dir.join("tunnel.token").exists());
    b.handle.wish(false);
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(!b.dir.join("tunnel.token").exists());
}

#[tokio::test]
async fn late_yes_after_off_stops_the_helper() {
    let b = blocked("late-yes");
    let mut seen = b.ctl.subscribe();
    click_on_and_wait_for_prompt(&b).await;
    b.handle.wish(false);
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(!b.log.lock().unwrap().contains(&"stop".to_string()));
    b.release.send(()).unwrap();
    for _ in 0..200 {
        b.ctl.tick().await;
        if b.log.lock().unwrap().contains(&"stop".to_string()) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    assert!(b.log.lock().unwrap().contains(&"stop".to_string()));
    assert_eq!(b.ctl.status(), TunnelStatus::Off);
    assert!(!b.ctl.has_orphan());
    assert!(!matches!(
        *seen.borrow_and_update(),
        TunnelStatus::On { .. }
    ));
}

#[tokio::test]
async fn new_on_waits_for_the_old_prompt() {
    let b = blocked("new-on-waits");
    click_on_and_wait_for_prompt(&b).await;
    b.handle.wish(false);
    tokio::time::sleep(Duration::from_millis(500)).await;
    b.handle.wish(true);
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert_eq!(b.calls.load(Ordering::SeqCst), 1, "no second window yet");
    b.release.send(()).unwrap();
    b.release.send(()).unwrap();
    let mut seen = b.ctl.subscribe();
    let on = seen.wait_for(|s| matches!(s, TunnelStatus::On { .. }));
    tokio::time::timeout(Duration::from_secs(20), on)
        .await
        .expect("on")
        .unwrap();
    assert_eq!(b.calls.load(Ordering::SeqCst), 2);
    let log = b.log.lock().unwrap().clone();
    let stop = log
        .iter()
        .position(|e| e == "stop")
        .expect("the old helper is stopped");
    assert!(log.iter().position(|e| e == "rebind:en0").unwrap() < stop);
}

#[tokio::test(start_paused = true)]
async fn helper_start_error_reaches_status_at_once() {
    let rig = Rig::new("start-error", FakeElevate::default(), Ok("en0".into()));
    *rig.link.current.lock().unwrap() = None;
    let (dir, ctl) = (rig.dir.clone(), Arc::new(rig.ctl));
    let starting = crate::node::output::spawn({
        let ctl = ctl.clone();
        async move { ctl.enable().await }
    });
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert_eq!(ctl.status(), TunnelStatus::Starting);
    launch::write_start_error(&launch::state_path(&dir), &"no default route");
    tokio::time::sleep(Duration::from_secs(2)).await;
    let status = ctl.status();
    let said = "the system service could not start: no default route";
    assert_eq!(status, TunnelStatus::Error(said.into()), "{status:?}");
    starting.await.unwrap();
}

/// Sockets that follow at once, but are slow to become plain again.
struct SlowPlain;

impl Rebind for SlowPlain {
    async fn rebind(&self, iface: Option<&str>) -> bool {
        if iface.is_none() {
            tokio::time::sleep(Duration::from_secs(30)).await;
        }
        true
    }
}

#[tokio::test(start_paused = true)]
async fn off_after_refusal_is_off_at_once() {
    let elevate = FakeElevate::answering(vec![Err(ElevateError::Refused)]);
    let link = Rig::new("off-refusal", FakeElevate::default(), Ok("en0".into())).link;
    let dir = temp_dir("off-refusal-ctl");
    let route = FakeRoute::new(Ok("en0".into()));
    let ctl = Arc::new(TunnelCtl::new(
        Arc::new(elevate),
        link,
        SlowPlain,
        route,
        dir,
        1080,
    ));
    let (handle, run) = actor(ctl.clone(), false);
    crate::node::output::spawn(run);
    handle.wish(true);
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert!(
        matches!(ctl.status(), TunnelStatus::Error(_)),
        "{:?}",
        ctl.status()
    );
    handle.wish(false);
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert_eq!(ctl.status(), TunnelStatus::Off);
}
