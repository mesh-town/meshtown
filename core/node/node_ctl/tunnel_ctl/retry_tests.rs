//! A second `true` wish: after a failed start it starts again; while the tunnel is on or starting it does nothing.

use std::sync::Arc;
use std::time::Duration;

use super::actor::actor;
use super::fakes::{running, Rig};
use super::TunnelStatus;
use crate::tunnel::elevate::{ElevateError, FakeElevate};

#[tokio::test(start_paused = true)]
async fn try_again_after_refused_prompt_starts_again() {
    let elevate = FakeElevate::answering(vec![Err(ElevateError::Refused), Ok(())]);
    let rig = Rig::new("retry-refused", elevate, Ok("en0".into()));
    *rig.link.current.lock().unwrap() = Some(running("en0"));
    let elevate = rig.elevate.clone();
    let ctl = Arc::new(rig.ctl);
    let (handle, run) = actor(ctl.clone(), false);
    crate::node::output::spawn(run);
    handle.wish(true);
    tokio::time::sleep(Duration::from_secs(5)).await;
    assert!(matches!(ctl.status(), TunnelStatus::Error(_)));
    assert_eq!(elevate.calls().len(), 1);
    handle.wish(true);
    tokio::time::sleep(Duration::from_secs(5)).await;
    assert_eq!(elevate.calls().len(), 2);
    assert_eq!(
        ctl.status(),
        TunnelStatus::On {
            iface: "en0".into()
        }
    );
}

#[tokio::test(start_paused = true)]
async fn wish_on_while_running_does_not_start_twice() {
    let rig = Rig::new("retry-running", FakeElevate::default(), Ok("en0".into()));
    *rig.link.current.lock().unwrap() = Some(running("en0"));
    let elevate = rig.elevate.clone();
    let ctl = Arc::new(rig.ctl);
    let (handle, run) = actor(ctl.clone(), false);
    crate::node::output::spawn(run);
    handle.wish(true);
    tokio::time::sleep(Duration::from_secs(5)).await;
    assert_eq!(
        ctl.status(),
        TunnelStatus::On {
            iface: "en0".into()
        }
    );
    handle.wish(true);
    tokio::time::sleep(Duration::from_secs(5)).await;
    assert_eq!(elevate.calls().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn wish_on_while_starting_does_not_start_twice() {
    let rig = Rig::new("retry-starting", FakeElevate::default(), Ok("en0".into()));
    *rig.link.current.lock().unwrap() = None;
    let elevate = rig.elevate.clone();
    let ctl = Arc::new(rig.ctl);
    let (handle, run) = actor(ctl.clone(), false);
    crate::node::output::spawn(run);
    handle.wish(true);
    tokio::time::sleep(Duration::from_secs(5)).await;
    assert_eq!(ctl.status(), TunnelStatus::Starting);
    handle.wish(true);
    tokio::time::sleep(Duration::from_secs(5)).await;
    assert_eq!(elevate.calls().len(), 1);
}
