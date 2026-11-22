use std::sync::Arc;
use std::time::Duration;

use super::fakes::{running, Rig};
use super::TunnelStatus;
use crate::tunnel::elevate::FakeElevate;

#[tokio::test(start_paused = true)]
async fn late_start_does_not_override_newer_state() {
    let rig = Rig::new("late-start", FakeElevate::default(), Ok("en0".into()));
    *rig.link.current.lock().unwrap() = None;
    let (link, ctl) = (rig.link.clone(), Arc::new(rig.ctl));
    let starting = crate::node::output::spawn({
        let ctl = ctl.clone();
        async move { ctl.enable().await }
    });
    tokio::time::sleep(Duration::from_secs(5)).await;
    assert_eq!(ctl.status(), TunnelStatus::Starting);
    // Another transition takes over while the old start is still waiting; then the helper answers.
    ctl.set(TunnelStatus::NeedsRepair);
    *link.current.lock().unwrap() = Some(running("en0"));
    starting.await.unwrap();
    assert_eq!(ctl.status(), TunnelStatus::NeedsRepair);
}
