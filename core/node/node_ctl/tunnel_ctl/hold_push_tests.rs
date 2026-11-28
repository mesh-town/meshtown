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
