//! The start and the interface change wait for every restarted slot to be up again.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::actor::actor;
use super::fakes::{FakeLink, FakeRoute, Log, LoggedElevate, Rig};
use super::links::{NodeRebind, Restart, Restarter, SlotProbe, SlotState};
use super::{TunnelCtl, TunnelStatus};
use crate::iface_bind::test_support::loopback_name;
use crate::transport::net_hyper::iface_hook::{set_out_iface, TEST_LOCK};
use crate::tunnel::elevate::FakeElevate;

/// One slot that shows the queued states in turn (then `Up`); every look at `Up` and every restart
/// is written into the log.
struct Script {
    states: Mutex<VecDeque<SlotState>>,
    restarts: AtomicU32,
    log: Log,
}

impl Script {
    fn new(log: &Log, states: &[SlotState]) -> Arc<Self> {
        Arc::new(Self {
            states: Mutex::new(states.iter().copied().collect()),
            restarts: AtomicU32::new(0),
            log: log.clone(),
        })
    }

    fn look(&self) -> SlotState {
        let next = self.states.lock().unwrap().pop_front();
        let seen = next.unwrap_or(SlotState::Up);
        if seen == SlotState::Up {
            self.log.lock().unwrap().push("up".into());
        }
        seen
    }

    fn ask(&self) -> Result<(), crate::web_gui::ActionError> {
        self.restarts.fetch_add(1, Ordering::SeqCst);
        self.log.lock().unwrap().push("restart".into());
        Ok(())
    }
}

#[derive(Clone)]
struct Slots(Vec<Arc<Script>>);

impl Restart for Slots {
    fn restarters(&self) -> Vec<Restarter> {
        Vec::new()
    }

    fn slots(&self) -> Vec<SlotProbe> {
        let probe = |s: &Arc<Script>| {
            let (a, b) = (s.clone(), s.clone());
            SlotProbe {
                restart: Box::new(move || a.ask()),
                state: Box::new(move || b.look()),
            }
        };
        self.0.iter().map(probe).collect()
    }
}

type Ctl = TunnelCtl<LoggedElevate, FakeLink, NodeRebind<Slots>, FakeRoute>;

fn ctl_on(rig: &Rig, slots: &Slots, iface: &str) -> Arc<Ctl> {
    let logged = LoggedElevate {
        inner: rig.elevate.clone(),
        log: rig.log.clone(),
        state: crate::tunnel::launch::state_path(&rig.dir),
        restores: rig.restores.clone(),
    };
    let route = FakeRoute::new(Ok(iface.into()));
    let rebind = NodeRebind(slots.clone());
    let ctl = TunnelCtl::new(
        Arc::new(logged),
        rig.link.clone(),
        rebind,
        route,
        rig.dir.clone(),
        1080,
    );
    Arc::new(ctl)
}

fn rig(name: &str) -> Rig {
    Rig::new(name, FakeElevate::default(), Ok("en0".into()))
}

use SlotState::{Failed, InFlight, Up};

#[tokio::test(start_paused = true)]
async fn spawn_waits_for_every_slot_up() {
    let _turn = TEST_LOCK.lock().await;
    set_out_iface(None);
    let rig = rig("slot-wait");
    let slots = Slots(vec![
        Script::new(&rig.log, &[InFlight, InFlight, InFlight, Up]),
        Script::new(&rig.log, &[InFlight; 8]),
    ]);
    let ctl = ctl_on(&rig, &slots, &loopback_name());
    ctl.enable().await;
    assert!(
        matches!(ctl.status(), TunnelStatus::On { .. }),
        "{:?}",
        ctl.status()
    );
    let events = rig.events();
    let spawn = events.iter().position(|e| e == "spawn").unwrap();
    let ups = events[..spawn].iter().filter(|e| *e == "up").count();
    assert_eq!(
        ups, 2,
        "both slots were seen up before the spawn: {events:?}"
    );
    assert_eq!(slots.0[1].restarts.load(Ordering::SeqCst), 1);
    set_out_iface(None);
}

#[tokio::test(start_paused = true)]
async fn late_proxy_port_reaches_helper() {
    let _turn = TEST_LOCK.lock().await;
    set_out_iface(None);
    let rig = rig("slot-port");
    let slots = Slots(vec![Script::new(&rig.log, &[InFlight; 14])]);
    let ctl = ctl_on(&rig, &slots, &loopback_name());
    let told = ctl.clone();
    crate::node::output::spawn(async move {
        tokio::time::sleep(Duration::from_secs(6)).await;
        told.shared.tell_proxy(true, 4242);
    });
    ctl.enable().await;
    let calls = rig.elevate.calls();
    assert_eq!(calls.len(), 1, "{calls:?}");
    assert!(calls[0].contains(&"4242".to_string()), "{calls:?}");
    set_out_iface(None);
}

#[tokio::test(start_paused = true)]
async fn failed_slot_start_is_retried_before_spawn() {
    let _turn = TEST_LOCK.lock().await;
    set_out_iface(None);
    let rig = rig("slot-retry");
    let slots = Slots(vec![Script::new(
        &rig.log,
        &[InFlight, Failed, InFlight, Up],
    )]);
    let ctl = ctl_on(&rig, &slots, &loopback_name());
    ctl.enable().await;
    assert!(matches!(ctl.status(), TunnelStatus::On { .. }));
    assert_eq!(slots.0[0].restarts.load(Ordering::SeqCst), 2);
    let events = rig.events();
    let spawn = events.iter().position(|e| e == "spawn").unwrap();
    assert!(events[..spawn].contains(&"up".to_string()), "{events:?}");
    set_out_iface(None);
}

#[tokio::test(start_paused = true)]
async fn slot_that_keeps_failing_fails_the_start() {
    let _turn = TEST_LOCK.lock().await;
    set_out_iface(None);
    let rig = rig("slot-fails");
    let slots = Slots(vec![Script::new(&rig.log, &[Failed; 50])]);
    let ctl = ctl_on(&rig, &slots, &loopback_name());
    ctl.enable().await;
    assert!(
        matches!(ctl.status(), TunnelStatus::Error(_)),
        "{:?}",
        ctl.status()
    );
    assert!(!rig.events().contains(&"spawn".to_string()));
    set_out_iface(None);
}

#[tokio::test(start_paused = true)]
async fn off_during_slot_wait_is_off_at_once() {
    let _turn = TEST_LOCK.lock().await;
    set_out_iface(None);
    let rig = rig("slot-off");
    let slots = Slots(vec![Script::new(&rig.log, &[InFlight; 400])]);
    let ctl = ctl_on(&rig, &slots, &loopback_name());
    let (handle, run) = actor(ctl.clone(), false);
    crate::node::output::spawn(run);
    handle.wish(true);
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert_eq!(ctl.status(), TunnelStatus::Starting);
    handle.wish(false);
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert_eq!(ctl.status(), TunnelStatus::Off);
    assert!(!rig.events().contains(&"spawn".to_string()));
    set_out_iface(None);
}

#[tokio::test(start_paused = true)]
async fn follow_waits_for_slots_up() {
    let _turn = TEST_LOCK.lock().await;
    set_out_iface(None);
    let rig = rig("slot-follow");
    let slots = Slots(vec![Script::new(&rig.log, &[])]);
    let ctl = ctl_on(&rig, &slots, &loopback_name());
    ctl.enable().await;
    assert!(matches!(ctl.status(), TunnelStatus::On { .. }));
    *rig.link.reloaded.lock().unwrap() = Some(super::fakes::running("en1"));
    *slots.0[0].states.lock().unwrap() = [InFlight, InFlight, InFlight].into();
    rig.log.lock().unwrap().clear();
    ctl.tick().await;
    let events = rig.events();
    assert_eq!(events, ["reload", "restart", "up", "reload"], "{events:?}");
    assert_eq!(
        ctl.status(),
        TunnelStatus::On {
            iface: "en1".into()
        }
    );
    set_out_iface(None);
}

#[tokio::test(start_paused = true)]
async fn off_during_follow_wait_skips_the_reload() {
    let _turn = TEST_LOCK.lock().await;
    set_out_iface(None);
    let rig = rig("slot-follow-off");
    let slots = Slots(vec![Script::new(&rig.log, &[])]);
    let ctl = ctl_on(&rig, &slots, &loopback_name());
    let (handle, run) = actor(ctl.clone(), false);
    crate::node::output::spawn(run);
    handle.wish(true);
    tokio::time::sleep(Duration::from_secs(3)).await;
    assert!(matches!(ctl.status(), TunnelStatus::On { .. }));
    *rig.link.reloaded.lock().unwrap() = Some(super::fakes::running("en1"));
    *slots.0[0].states.lock().unwrap() = [InFlight; 400].into();
    rig.log.lock().unwrap().clear();
    // The next look at the helper sees the new interface and waits for the slot.
    tokio::time::sleep(Duration::from_secs(6)).await;
    handle.wish(false);
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert_eq!(ctl.status(), TunnelStatus::Off);
    let events = rig.events();
    let reloads = events.iter().filter(|e| *e == "reload").count();
    assert!(events.contains(&"restart".to_string()), "{events:?}");
    assert_eq!(reloads, 1, "{events:?}");
    set_out_iface(None);
}
