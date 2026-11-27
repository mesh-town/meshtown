//! `NodeRebind` against a stand-in for the node's restart.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use super::fakes::{FakeRoute, LoggedElevate, RefusedRebind, Rig};
use super::links::{NodeRebind, Rebind, Restart, Restarter};
use super::{TunnelCtl, TunnelStatus};
use crate::iface_bind::test_support::loopback_name;
use crate::transport::net_hyper::iface_hook::{set_out_iface, tunnel_iface, TEST_LOCK};
use crate::tunnel::elevate::FakeElevate;
use crate::web_gui::ActionError;

/// Answers the queued results, then `Ok`; counts the calls.
#[derive(Clone, Default)]
struct FakeRestart {
    calls: Arc<AtomicU32>,
    queued: Arc<Mutex<Vec<Result<(), ActionError>>>>,
}

impl Restart for FakeRestart {
    fn restarters(&self) -> Vec<Restarter> {
        let this = self.clone();
        vec![Box::new(move || {
            this.calls.fetch_add(1, Ordering::SeqCst);
            let mut queued = this.queued.lock().unwrap();
            match queued.is_empty() {
                true => Ok(()),
                false => queued.remove(0),
            }
        })]
    }
}

/// Two slots: A takes the restart, B is busy twice first; each call is counted.
#[derive(Clone, Default)]
struct TwoSlots {
    a: Arc<AtomicU32>,
    b: Arc<AtomicU32>,
}

impl Restart for TwoSlots {
    fn restarters(&self) -> Vec<Restarter> {
        let (a, b) = (self.a.clone(), self.b.clone());
        let first: Restarter = Box::new(move || {
            a.fetch_add(1, Ordering::SeqCst);
            Ok(())
        });
        let second: Restarter = Box::new(move || match b.fetch_add(1, Ordering::SeqCst) {
            0 | 1 => busy(),
            _ => Ok(()),
        });
        vec![first, second]
    }
}

fn busy() -> Result<(), ActionError> {
    Err(ActionError::Busy("starting".into()))
}

#[tokio::test(start_paused = true)]
async fn node_rebind_sets_name_and_restarts() {
    let _turn = TEST_LOCK.lock().await;
    let name = loopback_name();
    set_out_iface(None);
    let restart = FakeRestart::default();
    let rebind = NodeRebind(restart.clone());
    assert!(rebind.rebind(Some(&name)).await);
    assert_eq!(tunnel_iface().current().as_deref(), Some(name.as_str()));
    assert_eq!(restart.calls.load(Ordering::SeqCst), 1);
    set_out_iface(None);
}

#[tokio::test(start_paused = true)]
async fn node_rebind_same_name_does_not_restart() {
    let _turn = TEST_LOCK.lock().await;
    let name = loopback_name();
    set_out_iface(None);
    let restart = FakeRestart::default();
    let rebind = NodeRebind(restart.clone());
    assert!(rebind.rebind(Some(&name)).await);
    assert!(rebind.rebind(Some(&name)).await);
    assert_eq!(restart.calls.load(Ordering::SeqCst), 1);
    set_out_iface(None);
}

#[tokio::test(start_paused = true)]
async fn node_rebind_waits_out_busy() {
    let _turn = TEST_LOCK.lock().await;
    let name = loopback_name();
    set_out_iface(None);
    let restart = FakeRestart::default();
    *restart.queued.lock().unwrap() = vec![busy(), busy(), busy()];
    let rebind = NodeRebind(restart.clone());
    assert!(rebind.rebind(Some(&name)).await);
    assert_eq!(restart.calls.load(Ordering::SeqCst), 4);
    set_out_iface(None);
}

#[tokio::test(start_paused = true)]
async fn node_rebind_gives_up_on_endless_busy() {
    let _turn = TEST_LOCK.lock().await;
    let name = loopback_name();
    set_out_iface(None);
    let restart = FakeRestart::default();
    *restart.queued.lock().unwrap() = (0..200).map(|_| busy()).collect();
    let rebind = NodeRebind(restart.clone());
    assert!(!rebind.rebind(Some(&name)).await);
    assert_eq!(restart.calls.load(Ordering::SeqCst), 120);
    set_out_iface(None);
}

#[tokio::test(start_paused = true)]
async fn enable_fails_when_restart_never_taken() {
    let rig = Rig::new("never-taken", FakeElevate::default(), Ok("en0".into()));
    let logged = LoggedElevate {
        inner: rig.elevate.clone(),
        log: rig.log.clone(),
        state: crate::tunnel::launch::state_path(&rig.dir),
        restores: rig.restores.clone(),
    };
    let ctl = TunnelCtl::new(
        Arc::new(logged),
        rig.link.clone(),
        RefusedRebind,
        FakeRoute::new(Ok("en0".into())),
        rig.dir.clone(),
        1080,
    );
    ctl.enable().await;
    assert!(matches!(ctl.status(), TunnelStatus::Error(_)));
    assert!(!rig.events().contains(&"spawn".to_string()));
}

#[tokio::test(start_paused = true)]
async fn node_rebind_retries_only_busy_slots() {
    let _turn = TEST_LOCK.lock().await;
    let name = loopback_name();
    set_out_iface(None);
    let slots = TwoSlots::default();
    let rebind = NodeRebind(slots.clone());
    assert!(rebind.rebind(Some(&name)).await);
    assert_eq!(slots.a.load(Ordering::SeqCst), 1);
    assert_eq!(slots.b.load(Ordering::SeqCst), 3);
    set_out_iface(None);
}
