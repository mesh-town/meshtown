//! A tunnel service that was lost under a wished VPN is started again once it answers; once per loss.

use std::sync::atomic::Ordering;

use super::fakes::Rig;
use super::TunnelStatus;
use crate::tunnel::elevate::{ElevateError, FakeElevate};

fn spawns(rig: &Rig) -> usize {
    rig.events().iter().filter(|e| *e == "spawn").count()
}

fn is_lost(status: TunnelStatus) -> bool {
    matches!(status, TunnelStatus::Error(why) if why.contains("stopped answering"))
}

/// A tunnel that is on, then loses the service: three ticks without an answer.
async fn lost(rig: &Rig) {
    rig.ctl.enable().await;
    *rig.link.current.lock().unwrap() = None;
    for _ in 0..3 {
        rig.ctl.tick().await;
    }
    assert!(is_lost(rig.ctl.status()), "{:?}", rig.ctl.status());
}

fn service_returns(rig: &Rig) {
    *rig.link.current.lock().unwrap() = Some(super::fakes::running("en0"));
    rig.link.answers.store(true, Ordering::SeqCst);
}

#[tokio::test(start_paused = true)]
async fn service_back_after_loss_reconnects() {
    let rig = Rig::new("reconnect", FakeElevate::default(), Ok("en0".into()));
    lost(&rig).await;
    assert_eq!(spawns(&rig), 1);
    service_returns(&rig);
    rig.ctl.tick().await;
    assert_eq!(
        rig.ctl.status(),
        TunnelStatus::On {
            iface: "en0".into()
        }
    );
    assert_eq!(spawns(&rig), 2);
}

#[tokio::test(start_paused = true)]
async fn silent_service_is_not_restarted() {
    let rig = Rig::new("reconnect-silent", FakeElevate::default(), Ok("en0".into()));
    lost(&rig).await;
    for _ in 0..20 {
        rig.ctl.tick().await;
    }
    assert!(is_lost(rig.ctl.status()), "{:?}", rig.ctl.status());
    assert_eq!(spawns(&rig), 1);
}

#[tokio::test(start_paused = true)]
async fn wish_off_after_loss_does_not_reconnect() {
    let rig = Rig::new("reconnect-off", FakeElevate::default(), Ok("en0".into()));
    lost(&rig).await;
    rig.ctl.shared.set_wish(false);
    let rebinds = |rig: &Rig| {
        rig.events()
            .iter()
            .filter(|e| e.starts_with("rebind"))
            .count()
    };
    let before = rebinds(&rig);
    service_returns(&rig);
    rig.ctl.tick().await;
    rig.ctl.tick().await;
    assert_eq!(spawns(&rig), 1);
    assert!(is_lost(rig.ctl.status()), "{:?}", rig.ctl.status());
    assert_eq!(rebinds(&rig), before);
}

#[tokio::test(start_paused = true)]
async fn failed_reconnect_is_made_once() {
    let elevate = FakeElevate::answering(vec![Ok(()), Err(ElevateError::Refused)]);
    let rig = Rig::new("reconnect-fails", elevate, Ok("en0".into()));
    lost(&rig).await;
    service_returns(&rig);
    for _ in 0..10 {
        rig.ctl.tick().await;
    }
    assert!(matches!(rig.ctl.status(), TunnelStatus::Error(_)));
    assert_eq!(spawns(&rig), 2);
}
