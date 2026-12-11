//! No service on the machine: nothing is released and the status does not stay `Error`.

use std::sync::atomic::Ordering;

use super::fakes::Rig;
use super::TunnelStatus;
use crate::tunnel::elevate::FakeElevate;

fn fresh(name: &str) -> Rig {
    Rig::new(name, FakeElevate::default(), Ok("en0".into()))
}

fn releases(rig: &Rig) -> usize {
    rig.events().iter().filter(|e| *e == "release").count()
}

#[tokio::test(start_paused = true)]
async fn off_without_service_does_not_release() {
    let rig = fresh("absent-no-release");
    rig.ctl
        .set(TunnelStatus::Error("the helper stopped".into()));
    rig.link.installed.store(false, Ordering::SeqCst);
    rig.ctl.shared.set_wish(false);
    rig.ctl.disable().await;
    assert_eq!(releases(&rig), 0, "{:?}", rig.events());
    assert_eq!(rig.ctl.status(), TunnelStatus::Off);
}

#[tokio::test(start_paused = true)]
async fn retry_lift_without_service_clears_error() {
    let rig = fresh("absent-retry");
    rig.ctl.enable().await;
    rig.link.release_fails.store(true, Ordering::SeqCst);
    rig.ctl.shared.set_wish(false);
    rig.ctl.disable().await;
    assert!(matches!(rig.ctl.status(), TunnelStatus::Error(_)));
    rig.link.installed.store(false, Ordering::SeqCst);
    let before = releases(&rig);
    rig.ctl.tick().await;
    assert_eq!(rig.ctl.status(), TunnelStatus::Off);
    assert_eq!(releases(&rig), before, "{:?}", rig.events());
}

#[tokio::test(start_paused = true)]
async fn off_with_service_still_releases() {
    let rig = fresh("present-releases");
    rig.ctl
        .set(TunnelStatus::Error("the helper stopped".into()));
    rig.ctl.shared.set_wish(false);
    rig.ctl.disable().await;
    assert_eq!(releases(&rig), 1, "{:?}", rig.events());
    assert_eq!(rig.ctl.status(), TunnelStatus::Off);
}
