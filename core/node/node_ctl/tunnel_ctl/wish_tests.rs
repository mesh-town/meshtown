//! The wishes for the tunnel while a start waits: the newest one counts.

use std::sync::Arc;
use std::time::Duration;

use super::actor::actor;
use super::fakes::{running, FakeRoute, Rig, TellingRebind};
use super::{TunnelCtl, TunnelStatus};
use crate::tunnel::elevate::FakeElevate;

/// A start whose helper never answers: the password window stays open.
fn open_window(name: &str) -> Rig {
    let rig = Rig::new(name, FakeElevate::default(), Ok("en0".into()));
    *rig.link.current.lock().unwrap() = None;
    rig
}

#[tokio::test(start_paused = true)]
async fn off_while_starting_cancels_the_prompt() {
    let rig = open_window("wish-off");
    let (log, elevate) = (rig.log.clone(), rig.elevate.clone());
    let ctl = Arc::new(rig.ctl);
    let (handle, run) = actor(ctl.clone(), false);
    crate::node::output::spawn(run);
    handle.wish(true);
    tokio::time::sleep(Duration::from_secs(5)).await;
    assert_eq!(ctl.status(), TunnelStatus::Starting);
    handle.wish(false);
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert_eq!(ctl.status(), TunnelStatus::Off);
    assert_eq!(elevate.cancels(), 1);
    let events = log.lock().unwrap().clone();
    assert!(events.contains(&"rebind:none".to_string()), "{events:?}");
    tokio::time::sleep(Duration::from_secs(120)).await;
    let spawns = log.lock().unwrap().iter().filter(|e| *e == "spawn").count();
    assert_eq!(spawns, 1);
    assert_eq!(ctl.status(), TunnelStatus::Off);
}

#[tokio::test(start_paused = true)]
async fn queued_wishes_act_on_the_last() {
    let rig = open_window("wish-queue");
    let elevate = rig.elevate.clone();
    let ctl = Arc::new(rig.ctl);
    let (handle, run) = actor(ctl.clone(), false);
    for on in [true, false, true, false, true] {
        handle.wish(on);
    }
    crate::node::output::spawn(run);
    // Past the first start's own timeout: the queue must not have left a second start behind.
    tokio::time::sleep(Duration::from_secs(70)).await;
    assert_eq!(elevate.calls().len(), 1);
}

/// "Off" while the start still waits for the proxy: no helper (no password window) is started at all.
#[tokio::test(start_paused = true)]
async fn off_during_proxy_wait_never_spawns() {
    let rig = Rig::new("wish-wait", FakeElevate::default(), Ok("en0".into()));
    let slot = Arc::new(std::sync::OnceLock::new());
    let rebind = TellingRebind {
        log: rig.log.clone(),
        port: 4243,
        on: true,
        handle: slot.clone(),
    };
    let ctl = TunnelCtl::new(
        rig.ctl.elevate.clone(),
        rig.link.clone(),
        rebind,
        FakeRoute::new(Ok("en0".into())),
        rig.dir.clone(),
        1080,
    );
    let ctl = Arc::new(ctl);
    let (handle, run) = actor(ctl.clone(), false);
    crate::node::output::spawn(run);
    let _ = slot.set(handle.clone());
    handle.wish(true);
    tokio::time::sleep(Duration::from_millis(50)).await;
    handle.wish(false);
    tokio::time::sleep(Duration::from_secs(30)).await;
    assert!(rig.elevate.calls().is_empty(), "{:?}", rig.elevate.calls());
    assert_eq!(rig.elevate.cancels(), 0);
    let events = rig.log.lock().unwrap().clone();
    assert!(events.contains(&"rebind:none".to_string()), "{events:?}");
    assert_eq!(ctl.status(), TunnelStatus::Off);
}

/// The password went in just before "off": the helper already wrote its state, so it is stopped, not forgotten.
#[tokio::test(start_paused = true)]
async fn off_after_helper_wrote_state_stops_it() {
    let rig = open_window("wish-state");
    let (log, dir, link) = (rig.log.clone(), rig.dir.clone(), rig.link.clone());
    let ctl = Arc::new(rig.ctl);
    let (handle, run) = actor(ctl.clone(), false);
    crate::node::output::spawn(run);
    handle.wish(true);
    tokio::time::sleep(Duration::from_secs(5)).await;
    std::fs::write(crate::tunnel::launch::state_path(&dir), b"{}").unwrap();
    // The helper answers from now on (no await before the wish: the start's own poll cannot see it).
    *link.current.lock().unwrap() = Some(running("en0"));
    handle.wish(false);
    // The helper takes the stop and removes its state file last.
    tokio::time::sleep(Duration::from_secs(2)).await;
    std::fs::remove_file(crate::tunnel::launch::state_path(&dir)).unwrap();
    tokio::time::sleep(Duration::from_secs(30)).await;
    let events = log.lock().unwrap().clone();
    assert!(events.contains(&"stop".to_string()), "{events:?}");
    assert_eq!(ctl.status(), TunnelStatus::Off);
    assert!(ctl.session().is_none());
}
