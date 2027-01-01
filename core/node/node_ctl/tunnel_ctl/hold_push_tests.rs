use super::super::fakes::Rig;
use super::super::links::Session;
use super::TunnelStatus;
use crate::tunnel::elevate::FakeElevate;
use crate::tunnel::service::proto::NOT_OWNER;
use serde_json::Value;

fn fresh(name: &str) -> Rig {
    Rig::new(name, FakeElevate::default(), Ok("en0".into()))
}

fn told(rig: &Rig) -> Vec<String> {
    let said = rig.events();
    said.into_iter()
        .filter(|e| e.starts_with("hold:"))
        .collect()
}

#[tokio::test]
async fn set_apps_while_off_tells_service() {
    // given: the VPN is off
    let rig = fresh("hold-push-off");
    rig.ctl.set_apps(vec!["new.exe".into()]);
    rig.ctl.set_hold(true);
    // when: the controller is told to pass the settings on
    rig.ctl.push_hold().await;
    // then: the service heard the list and the strictness, the status is as it was
    assert_eq!(told(&rig), vec!["hold:new.exe:true".to_string()]);
    assert_eq!(rig.ctl.status(), TunnelStatus::Off);
}

#[tokio::test]
async fn set_apps_while_on_tells_service() {
    let rig = fresh("hold-push-on");
    rig.ctl.set(TunnelStatus::On {
        iface: "en0".into(),
    });
    rig.ctl.set_apps(vec!["new.exe".into()]);
    rig.ctl.push_hold().await;
    assert_eq!(told(&rig), vec!["hold:new.exe:false".to_string()]);
}

#[tokio::test(start_paused = true)]
async fn start_sends_list_after_on() {
    // given: a list set before the start
    let rig = fresh("hold-push-start");
    rig.ctl.set_apps(vec!["new.exe".into()]);
    // when: the tunnel starts and reaches `On`
    rig.ctl.enable().await;
    // then: the service heard the current list once, after `On`
    assert!(matches!(rig.ctl.status(), TunnelStatus::On { .. }));
    assert_eq!(told(&rig), vec!["hold:new.exe:false".to_string()]);
}

#[tokio::test]
async fn failure_with_a_session_is_left_alone() {
    let rig = fresh("hold-push-kept");
    rig.ctl.lock().session = Some(Session {
        port: 1,
        token: "t".into(),
    });
    rig.ctl.set(TunnelStatus::Error("x".into()));
    rig.ctl.push_hold().await;
    assert!(told(&rig).is_empty());
}

#[tokio::test]
async fn failure_without_a_session_tells_service() {
    let rig = fresh("hold-push-error");
    rig.ctl.set(TunnelStatus::Error("x".into()));
    rig.ctl.push_hold().await;
    assert_eq!(told(&rig), vec!["hold:".to_string() + ":false"]);
    assert_eq!(rig.ctl.status(), TunnelStatus::Error("x".into()));
}

/// Waits up to a second for `n` `hold:` events and returns them.
async fn told_after_wait(log: &super::super::fakes::Log, n: usize) -> Vec<String> {
    for _ in 0..100 {
        let said: Vec<String> = log
            .lock()
            .unwrap()
            .iter()
            .filter(|e| e.starts_with("hold:"))
            .cloned()
            .collect();
        if said.len() >= n {
            return said;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    panic!("the service was not told {n} times");
}

#[tokio::test]
async fn handle_set_apps_and_strict_reach_service() {
    // given: a running actor over fake links, the VPN off
    let rig = fresh("hold-push-handle");
    let log = rig.log.clone();
    let ctl = std::sync::Arc::new(rig.ctl);
    let (handle, run) = super::super::actor::actor(ctl.clone(), false);
    crate::node::output::spawn(run);
    // when: the page changes the list, then the strictness
    handle.set_apps(vec!["new.exe".into()]);
    assert_eq!(
        told_after_wait(&log, 1).await,
        vec!["hold:new.exe:false".to_string()]
    );
    handle.set_hold(true);
    // then: the service heard both, in order, and the status is as it was
    let said = told_after_wait(&log, 2).await;
    assert_eq!(said[1], "hold:new.exe:true");
    assert_eq!(ctl.status(), TunnelStatus::Off);
}

const NFT: &str =
    "the helper refused: \"cannot keep the VPN apps offline: Install nftables: no nft\"";

#[tokio::test]
async fn refused_hold_shows_on_status() {
    // given: the service refuses the list
    let rig = fresh("hold-push-refused");
    *rig.link.hold_fails.lock().unwrap() = Some(NFT.into());
    // when: the controller passes the list on
    rig.ctl.push_hold().await;
    // then: the page block carries the service's words without the channel's prefix
    let why = rig.ctl.shared().hold_error();
    let block = rig.ctl.status().block_with(false, why.as_deref());
    assert_eq!(
        block["hold_error"],
        "cannot keep the VPN apps offline: Install nftables: no nft"
    );
}

#[tokio::test]
async fn taken_hold_clears_the_error() {
    let rig = fresh("hold-push-cleared");
    *rig.link.hold_fails.lock().unwrap() = Some(NFT.into());
    rig.ctl.push_hold().await;
    *rig.link.hold_fails.lock().unwrap() = None;
    rig.ctl.push_hold().await;
    assert_eq!(rig.ctl.shared().hold_error(), None);
}

#[tokio::test]
async fn a_tunnel_of_another_user_is_not_an_error() {
    // given: an error from an earlier refusal
    let rig = fresh("hold-push-other-user");
    *rig.link.hold_fails.lock().unwrap() = Some(NFT.into());
    rig.ctl.push_hold().await;
    assert!(rig.ctl.shared().hold_error().is_some());
    // when: the tunnel is now of another user
    let refused = format!("the helper refused: \"{NOT_OWNER}\"");
    *rig.link.hold_fails.lock().unwrap() = Some(refused);
    rig.ctl.push_hold().await;
    // then: the page shows no error
    assert_eq!(rig.ctl.shared().hold_error(), None);
}

#[tokio::test]
async fn silent_service_keeps_no_error() {
    let rig = fresh("hold-push-silent");
    *rig.link.hold_fails.lock().unwrap() = Some("no answer".into());
    rig.ctl.push_hold().await;
    assert_eq!(rig.ctl.shared().hold_error(), None);
    assert_eq!(rig.ctl.status().block(false)["hold_error"], Value::Null);
}
