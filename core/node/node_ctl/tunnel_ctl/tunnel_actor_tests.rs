use std::sync::mpsc as std_mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use super::actor::actor;
use super::fakes::{running, FakeLink, FakeRebind, FakeRoute, Log, Rig};
use super::{TunnelCtl, TunnelStatus};
use crate::tunnel::elevate::{Elevate, ElevateError, FakeElevate, LateRefusal};
use crate::tunnel::HelperArgs;

fn rig(name: &str) -> Rig {
    Rig::new(name, FakeElevate::default(), Ok("en0".into()))
}

#[tokio::test(start_paused = true)]
async fn actor_serializes_enable_and_disable() {
    let rig = rig("actor-serial");
    let log = rig.log.clone();
    let ctl = Arc::new(rig.ctl);
    let (handle, run) = actor(ctl.clone(), false);
    crate::node::output::spawn(run);
    handle.wish(true);
    tokio::time::sleep(Duration::from_secs(5)).await;
    handle.wish(false);
    tokio::time::sleep(Duration::from_secs(120)).await;
    assert_eq!(ctl.status(), TunnelStatus::Off);
    let mut events = log.lock().unwrap().clone();
    events.retain(|e| e != "reload" && e != "status");
    assert_eq!(
        events,
        [
            "rebind:en0",
            "spawn",
            "hold::false",
            "stop",
            "release",
            "rebind:none"
        ]
    );
}

/// Blocks in `spawn_helper` until released: a start that waits for a password.
struct BlockingElevate(Mutex<std_mpsc::Receiver<()>>);

impl Elevate for BlockingElevate {
    fn spawn_helper(&self, _: &HelperArgs) -> Result<LateRefusal, ElevateError> {
        let released = self.0.lock().unwrap().recv_timeout(Duration::from_secs(5));
        released.map_err(|_| ElevateError::Os(std::io::Error::other("never released")))?;
        Ok(LateRefusal::none())
    }
}

#[tokio::test]
async fn enable_runs_spawn_off_the_runtime() {
    let (release, gate) = std_mpsc::channel();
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
    let dir = super::fakes::temp_dir("off-runtime");
    let ctl = TunnelCtl::new(
        Arc::new(BlockingElevate(Mutex::new(gate))),
        link,
        FakeRebind(log),
        FakeRoute::new(Ok("en0".into())),
        dir,
        1080,
    );
    let ctl = Arc::new(ctl);
    let (handle, run) = actor(ctl.clone(), false);
    crate::node::output::spawn(run);
    let begun = Instant::now();
    handle.wish(true);
    // The runtime is free while the start waits: this sleep ends long before the gate's own timeout.
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(ctl.status(), TunnelStatus::Starting);
    release.send(()).unwrap();
    let mut seen = ctl.subscribe();
    let on = seen.wait_for(|s| matches!(s, TunnelStatus::On { .. }));
    tokio::time::timeout(Duration::from_secs(3), on)
        .await
        .expect("on in time")
        .unwrap();
    assert!(begun.elapsed() < Duration::from_secs(3));
}

#[tokio::test(start_paused = true)]
async fn tick_sends_reload() {
    let rig = rig("tick-reload");
    rig.ctl.enable().await;
    rig.log.lock().unwrap().clear();
    rig.ctl.tick().await;
    rig.ctl.tick().await;
    let reloads = rig.events().iter().filter(|e| *e == "reload").count();
    assert_eq!(reloads, 2, "every tick: {:?}", rig.events());
}

#[tokio::test(start_paused = true)]
async fn three_misses_before_error() {
    let rig = rig("three-misses");
    rig.ctl.enable().await;
    *rig.link.current.lock().unwrap() = None;
    for _ in 0..2 {
        rig.ctl.tick().await;
        assert!(matches!(rig.ctl.status(), TunnelStatus::On { .. }));
    }
    rig.ctl.tick().await;
    let status = rig.ctl.status();
    assert!(matches!(status, TunnelStatus::Error(_)), "{status:?}");
}

#[tokio::test(start_paused = true)]
async fn an_answer_resets_the_misses() {
    let rig = rig("misses-reset");
    rig.ctl.enable().await;
    *rig.link.current.lock().unwrap() = None;
    rig.ctl.tick().await;
    rig.ctl.tick().await;
    *rig.link.current.lock().unwrap() = Some(running("en0"));
    rig.ctl.tick().await;
    *rig.link.current.lock().unwrap() = None;
    rig.ctl.tick().await;
    rig.ctl.tick().await;
    assert!(matches!(rig.ctl.status(), TunnelStatus::On { .. }));
}

#[tokio::test(start_paused = true)]
async fn unreadable_state_needs_repair() {
    let rig = rig("unreadable");
    rig.ctl.enable().await;
    // The helper is silent and its state file cannot be read: the stop can never be confirmed.
    std::fs::write(crate::tunnel::launch::state_path(&rig.dir), "not json").unwrap();
    *rig.link.current.lock().unwrap() = None;
    for _ in 0..3 {
        rig.ctl.tick().await;
    }
    assert!(
        matches!(rig.ctl.status(), TunnelStatus::Error(_)),
        "held first"
    );
    for _ in 0..3 {
        rig.ctl.tick().await;
    }
    assert_eq!(rig.ctl.status(), TunnelStatus::NeedsRepair);
    assert!(
        !rig.events().contains(&"rebind:none".to_string()),
        "binding stays"
    );
    rig.ctl.repair().await.unwrap();
    assert_eq!(rig.ctl.status(), TunnelStatus::Off);
    assert_eq!(rig.events().last().unwrap(), "rebind:none");
}

#[tokio::test(start_paused = true)]
async fn enable_refused_when_proxy_off() {
    let rig = rig("proxy-off-enable");
    rig.ctl.set_proxy(false);
    rig.ctl.enable().await;
    let status = rig.ctl.status();
    assert!(
        matches!(&status, TunnelStatus::Error(why) if why.contains("proxy")),
        "{status:?}"
    );
    assert!(rig.elevate.calls().is_empty(), "no helper started");
}

#[tokio::test(start_paused = true)]
async fn proxy_off_stops_tunnel() {
    let rig = rig("proxy-off-stop");
    rig.ctl.enable().await;
    rig.ctl.set_proxy(false);
    rig.ctl.tick().await;
    let status = rig.ctl.status();
    assert!(
        matches!(&status, TunnelStatus::Error(why) if why.contains("proxy")),
        "{status:?}"
    );
    assert!(rig.events().contains(&"stop".to_string()));
    assert_eq!(rig.events().last().unwrap(), "rebind:none");
}

#[tokio::test(start_paused = true)]
async fn handle_says_starting_while_the_on_wish_waits_behind_the_stop() {
    let (ctl, gate) = super::fakes::gated_ctl("starting-behind-stop");
    let ctl = Arc::new(ctl);
    let (handle, run) = actor(ctl.clone(), false);
    crate::node::output::spawn(run);
    handle.wish(true);
    tokio::time::sleep(Duration::from_secs(5)).await;
    assert!(matches!(handle.status(), TunnelStatus::On { .. }));
    handle.wish(false);
    tokio::time::sleep(Duration::from_secs(5)).await;
    assert_eq!(handle.status(), TunnelStatus::Off, "the stop is blocked");
    handle.wish(true);
    assert_eq!(handle.status(), TunnelStatus::Starting);
    assert_eq!(ctl.status(), TunnelStatus::Off);
    gate.notify_one();
    tokio::time::sleep(Duration::from_secs(5)).await;
    assert!(matches!(handle.status(), TunnelStatus::On { .. }));
}

#[tokio::test(start_paused = true)]
async fn handle_says_off_when_no_wish_waits() {
    let (ctl, gate) = super::fakes::gated_ctl("off-no-wish");
    let ctl = Arc::new(ctl);
    let (handle, run) = actor(ctl.clone(), false);
    crate::node::output::spawn(run);
    handle.wish(false);
    gate.notify_one();
    tokio::time::sleep(Duration::from_secs(5)).await;
    assert_eq!(handle.status(), TunnelStatus::Off, "only an off wish");
    handle.wish(true);
    tokio::time::sleep(Duration::from_secs(5)).await;
    handle.wish(false);
    gate.notify_one();
    tokio::time::sleep(Duration::from_secs(5)).await;
    assert_eq!(handle.status(), TunnelStatus::Off, "the on wish was done");
}

#[tokio::test(start_paused = true)]
async fn handle_status_follows_the_newest_wish() {
    let (ctl, _gate) = super::fakes::gated_ctl("newest-wish");
    let ctl = Arc::new(ctl);
    let (handle, run) = actor(ctl.clone(), false);
    crate::node::output::spawn(run);
    handle.wish(true);
    tokio::time::sleep(Duration::from_secs(5)).await;
    handle.wish(false);
    tokio::time::sleep(Duration::from_secs(5)).await;
    handle.wish(true);
    handle.wish(false);
    assert_eq!(handle.status(), TunnelStatus::Off);
}
