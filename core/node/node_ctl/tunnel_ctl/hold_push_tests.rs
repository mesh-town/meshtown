use super::super::fakes::Rig;
use super::super::links::Session;
use super::TunnelStatus;
use crate::tunnel::elevate::FakeElevate;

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
async fn set_apps_while_on_does_not() {
    let rig = fresh("hold-push-on");
    rig.ctl.set(TunnelStatus::On {
        iface: "en0".into(),
    });
    rig.ctl.set_apps(vec!["new.exe".into()]);
    rig.ctl.push_hold().await;
    assert!(told(&rig).is_empty());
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
