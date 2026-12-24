//! No service on the machine: nothing is released, the status does not stay `Error`, and a lost tunnel says that
//! the service is not installed.

use std::sync::atomic::Ordering;

use super::fakes::Rig;
use super::notes::OFFLINE_NOTE;
use super::upkeep::{NOT_INSTALLED, STOPPED};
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

/// A strict tunnel that is on, then gets no answer for three ticks; `installed` says whether the service is there.
async fn lost_strict(name: &str, installed: bool) -> Rig {
    let rig = fresh(name);
    rig.ctl.set_hold(true);
    rig.ctl.enable().await;
    *rig.link.current.lock().unwrap() = None;
    rig.link.installed.store(installed, Ordering::SeqCst);
    for _ in 0..3 {
        rig.ctl.tick().await;
    }
    rig
}

#[tokio::test(start_paused = true)]
async fn removed_service_says_not_installed_without_offline_note() {
    let rig = lost_strict("absent-removed", false).await;
    assert_eq!(rig.ctl.status(), TunnelStatus::Error(NOT_INSTALLED.into()));
}

#[tokio::test(start_paused = true)]
async fn silent_service_that_is_installed_keeps_offline_note() {
    let rig = lost_strict("absent-silent", true).await;
    let want = format!("{STOPPED}.{OFFLINE_NOTE}");
    assert_eq!(rig.ctl.status(), TunnelStatus::Error(want));
}

#[tokio::test(start_paused = true)]
async fn not_installed_reason_gets_no_offline_note() {
    let rig = fresh("absent-no-note");
    rig.ctl.set_hold(true);
    rig.ctl.enable().await;
    rig.ctl.fail(NOT_INSTALLED.into()).await;
    assert_eq!(rig.ctl.status(), TunnelStatus::Error(NOT_INSTALLED.into()));
}
