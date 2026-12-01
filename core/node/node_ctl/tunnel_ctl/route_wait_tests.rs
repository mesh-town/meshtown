//! A start that found no default route is made again once there is one; no other failure is repeated.

use std::sync::atomic::Ordering;

use super::fakes::Rig;
use super::TunnelStatus;
use crate::tunnel::elevate::{ElevateError, FakeElevate};

const WAITING: &str =
    "there is no internet connection. Mesh Town turns on the virtual network when the internet connection works again.";

fn offline(name: &str) -> Rig {
    let rig = Rig::new(name, FakeElevate::default(), Ok("en0".into()));
    rig.no_route.store(true, Ordering::SeqCst);
    rig
}

fn has_hold(rig: &Rig, call: usize) -> bool {
    rig.elevate.calls()[call].contains(&"--hold".to_string())
}

#[tokio::test(start_paused = true)]
async fn no_route_then_route_starts_on_tick() {
    let rig = offline("route-wait-start");
    rig.ctl.set_hold(true);
    rig.ctl.enable().await;
    assert_eq!(rig.ctl.status(), TunnelStatus::Error(WAITING.into()));
    assert!(rig.elevate.calls().is_empty());
    rig.no_route.store(false, Ordering::SeqCst);
    rig.ctl.tick().await;
    assert_eq!(
        rig.ctl.status(),
        TunnelStatus::On {
            iface: "en0".into()
        }
    );
    assert!(has_hold(&rig, 0));
}

#[tokio::test(start_paused = true)]
async fn no_route_strict_flag_follows_current_strict() {
    let rig = offline("route-wait-strict");
    rig.ctl.enable().await;
    rig.ctl.set_hold(true);
    rig.no_route.store(false, Ordering::SeqCst);
    rig.ctl.tick().await;
    assert!(has_hold(&rig, 0));
}

#[tokio::test(start_paused = true)]
async fn no_route_wish_off_no_retry() {
    let rig = offline("route-wait-off");
    rig.ctl.enable().await;
    rig.ctl.shared.set_wish(false);
    rig.ctl.disable().await;
    rig.no_route.store(false, Ordering::SeqCst);
    rig.ctl.tick().await;
    assert_eq!(rig.ctl.status(), TunnelStatus::Off);
    assert!(rig.elevate.calls().is_empty());
    assert!(!rig.ctl.lock().no_route);
}

#[tokio::test(start_paused = true)]
async fn no_route_still_none_stays_error() {
    let rig = offline("route-wait-none");
    rig.ctl.enable().await;
    rig.ctl.tick().await;
    assert_eq!(rig.ctl.status(), TunnelStatus::Error(WAITING.into()));
    assert!(rig.elevate.calls().is_empty());
}

#[tokio::test(start_paused = true)]
async fn other_failure_not_retried() {
    let rig = Rig::new("route-wait-other", FakeElevate::default(), Ok("en0".into()));
    *rig.link.current.lock().unwrap() = Some(crate::tunnel::client::Reply {
        state: "failed".into(),
        iface: String::new(),
        reason: "the system service could not start".into(),
        proto: 0,
    });
    rig.ctl.enable().await;
    let said = rig.ctl.status();
    assert!(matches!(said, TunnelStatus::Error(_)));
    let started = rig.elevate.calls().len();
    rig.ctl.tick().await;
    assert_eq!(rig.ctl.status(), said);
    assert_eq!(rig.elevate.calls().len(), started);
}

#[tokio::test(start_paused = true)]
async fn offline_note_gets_period() {
    let note = " Apps in the virtual network stay offline until you turn the virtual network off.";
    let rig = Rig::new(
        "route-wait-period",
        FakeElevate::default(),
        Ok("en0".into()),
    );
    rig.ctl.set_hold(true);
    rig.ctl.enable().await;
    rig.ctl
        .fail("the system service stopped answering".into())
        .await;
    let want = format!("the system service stopped answering.{note}");
    assert_eq!(rig.ctl.status(), TunnelStatus::Error(want));

    let rig = Rig::new("route-wait-dot", FakeElevate::default(), Ok("en0".into()));
    rig.ctl.set_hold(true);
    rig.ctl.enable().await;
    rig.ctl
        .fail("the system service stopped answering.".into())
        .await;
    let want = format!("the system service stopped answering.{note}");
    assert_eq!(rig.ctl.status(), TunnelStatus::Error(want));
}

#[tokio::test(start_paused = true)]
async fn no_route_then_refusal_not_retried() {
    let refused = FakeElevate::answering(vec![Err(ElevateError::Refused)]);
    let rig = Rig::new("route-wait-refused", refused, Ok("en0".into()));
    rig.no_route.store(true, Ordering::SeqCst);
    rig.ctl.enable().await;
    rig.no_route.store(false, Ordering::SeqCst);
    // The network is back, the start is made again and the password window is refused.
    rig.ctl.tick().await;
    assert_eq!(rig.elevate.calls().len(), 1);
    let status = rig.ctl.status();
    assert!(matches!(&status, TunnelStatus::Error(w) if !w.contains("network is back")));
    assert!(!rig.ctl.lock().no_route);
    rig.ctl.tick().await;
    rig.ctl.tick().await;
    assert_eq!(rig.elevate.calls().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn no_route_still_none_keeps_status_quiet() {
    let rig = offline("route-wait-quiet");
    rig.ctl.enable().await;
    let rx = rig.ctl.subscribe();
    rig.ctl.tick().await;
    assert!(!rx.has_changed().unwrap());
}

const OTHER: &str = "another VPN (utun4) already carries your internet traffic. Mesh Town turns on the virtual network when that VPN turns off.";

fn blocked(name: &str) -> Rig {
    Rig::new(name, FakeElevate::default(), Err("utun4".into()))
}

#[tokio::test(start_paused = true)]
async fn other_tunnel_start_is_made_again_once_it_is_gone() {
    let rig = blocked("route-wait-other-gone");
    rig.ctl.enable().await;
    assert_eq!(rig.ctl.status(), TunnelStatus::Error(OTHER.into()));
    assert!(rig.elevate.calls().is_empty());
    rig.other_gone.store(true, Ordering::SeqCst);
    rig.ctl.tick().await;
    assert!(matches!(rig.ctl.status(), TunnelStatus::On { .. }));
}

#[tokio::test(start_paused = true)]
async fn other_tunnel_still_there_is_not_started() {
    let rig = blocked("route-wait-other-still");
    rig.ctl.enable().await;
    let said = TunnelStatus::Error(OTHER.into());
    assert_eq!(rig.ctl.status(), said);
    rig.ctl.tick().await;
    rig.ctl.tick().await;
    assert_eq!(rig.ctl.status(), said);
    assert!(rig.elevate.calls().is_empty());
}

fn helper_says(rig: &Rig, reason: &str) {
    *rig.link.current.lock().unwrap() = Some(crate::tunnel::client::Reply {
        state: "failed".into(),
        iface: String::new(),
        reason: reason.into(),
        proto: 0,
    });
}

fn helper_runs(rig: &Rig) {
    *rig.link.current.lock().unwrap() = Some(crate::tunnel::client::Reply {
        state: "running".into(),
        iface: "en0".into(),
        reason: String::new(),
        proto: 0,
    });
}

#[tokio::test(start_paused = true)]
async fn helper_no_route_waits_for_route() {
    let rig = Rig::new("helper-no-route", FakeElevate::default(), Ok("en0".into()));
    helper_says(&rig, "there is no internet connection");
    rig.ctl.enable().await;
    let want = format!(
        "the system service could not start: there is no internet connection.{}",
        super::notes::WAITING_NOTE
    );
    assert_eq!(rig.ctl.status(), TunnelStatus::Error(want));
    helper_runs(&rig);
    rig.ctl.tick().await;
    assert!(matches!(rig.ctl.status(), TunnelStatus::On { .. }));
}

#[tokio::test(start_paused = true)]
async fn helper_other_tunnel_is_final() {
    let rig = Rig::new(
        "helper-other-tunnel",
        FakeElevate::default(),
        Ok("en0".into()),
    );
    helper_says(
        &rig,
        "another VPN (utun4) already carries your internet traffic",
    );
    rig.ctl.enable().await;
    assert!(!rig.ctl.waits_for_route());
    let want =
        "the system service could not start: another VPN (utun4) already carries your internet traffic";
    assert_eq!(rig.ctl.status(), TunnelStatus::Error(want.into()));
}

#[tokio::test(start_paused = true)]
async fn helper_other_failure_is_not_retried() {
    let rig = Rig::new("helper-other", FakeElevate::default(), Ok("en0".into()));
    helper_says(&rig, "the tunnel device is busy");
    rig.ctl.enable().await;
    let said = rig.ctl.status();
    assert!(matches!(said, TunnelStatus::Error(_)));
    assert!(!rig.ctl.lock().no_route);
    helper_runs(&rig);
    let started = rig.elevate.calls().len();
    rig.ctl.tick().await;
    assert_eq!(rig.ctl.status(), said);
    assert_eq!(rig.elevate.calls().len(), started);
}
