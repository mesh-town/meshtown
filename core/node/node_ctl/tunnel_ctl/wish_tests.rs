//! The wishes for the tunnel while a start waits: the newest one counts.

use std::sync::Arc;
use std::time::Duration;

use super::actor::actor;
use super::fakes::Rig;
use super::TunnelStatus;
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
