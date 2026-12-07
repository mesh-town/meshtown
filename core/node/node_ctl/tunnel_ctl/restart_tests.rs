//! A service that restarts under a running tunnel is started again in one tick; a silent one needs three misses.

use std::sync::atomic::Ordering;

use super::fakes::Rig;
use super::TunnelStatus;
use crate::tunnel::client::Reply;
use crate::tunnel::elevate::FakeElevate;

fn state(word: &str) -> Reply {
    Reply {
        state: word.into(),
        iface: String::new(),
        reason: String::new(),
        proto: 0,
    }
}

fn spawns(rig: &Rig) -> usize {
    rig.events().iter().filter(|e| *e == "spawn").count()
}

fn is_lost(status: TunnelStatus) -> bool {
    matches!(status, TunnelStatus::Error(why) if why.contains("stopped answering"))
}

#[tokio::test(start_paused = true)]
async fn restarted_service_starts_again_in_one_tick() {
    let rig = Rig::new("restart-one", FakeElevate::default(), Ok("en0".into()));
    rig.ctl.enable().await;
    rig.link.queued.lock().unwrap().push_back(state("off"));
    rig.link.answers.store(true, Ordering::SeqCst);
    rig.ctl.tick().await;
    assert_eq!(spawns(&rig), 2);
    let on = TunnelStatus::On {
        iface: "en0".into(),
    };
    assert_eq!(rig.ctl.status(), on);
}

#[tokio::test(start_paused = true)]
async fn silent_service_still_needs_three_misses() {
    let rig = Rig::new("restart-silent", FakeElevate::default(), Ok("en0".into()));
    rig.ctl.enable().await;
    *rig.link.current.lock().unwrap() = None;
    for _ in 0..2 {
        rig.ctl.tick().await;
    }
    assert!(matches!(rig.ctl.status(), TunnelStatus::On { .. }));
    rig.ctl.tick().await;
    assert!(is_lost(rig.ctl.status()), "{:?}", rig.ctl.status());
}

#[tokio::test(start_paused = true)]
async fn other_state_counts_as_miss() {
    let rig = Rig::new("restart-other", FakeElevate::default(), Ok("en0".into()));
    rig.ctl.enable().await;
    *rig.link.current.lock().unwrap() = Some(state("idle"));
    rig.link.answers.store(true, Ordering::SeqCst);
    for _ in 0..2 {
        rig.ctl.tick().await;
    }
    assert!(matches!(rig.ctl.status(), TunnelStatus::On { .. }));
    assert_eq!(spawns(&rig), 1);
    rig.ctl.tick().await;
    assert!(is_lost(rig.ctl.status()), "{:?}", rig.ctl.status());
}

#[tokio::test(start_paused = true)]
async fn restarted_service_with_vpn_wished_off_does_not_start() {
    let rig = Rig::new("restart-off", FakeElevate::default(), Ok("en0".into()));
    rig.ctl.enable().await;
    rig.ctl.shared.set_wish(false);
    rig.link.queued.lock().unwrap().push_back(state("off"));
    rig.link.answers.store(true, Ordering::SeqCst);
    rig.ctl.tick().await;
    assert_eq!(spawns(&rig), 1);
    let status = rig.ctl.status();
    assert!(
        !matches!(status, TunnelStatus::On { .. } | TunnelStatus::Starting),
        "{status:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn restarted_service_starts_once_it_answers_again() {
    let rig = Rig::new("restart-later", FakeElevate::default(), Ok("en0".into()));
    rig.ctl.enable().await;
    rig.link.queued.lock().unwrap().push_back(state("off"));
    rig.link.answers.store(false, Ordering::SeqCst);
    rig.ctl.tick().await;
    assert!(is_lost(rig.ctl.status()), "{:?}", rig.ctl.status());
    assert_eq!(spawns(&rig), 1);
    rig.link.answers.store(true, Ordering::SeqCst);
    *rig.link.current.lock().unwrap() = Some(super::fakes::running("en0"));
    rig.ctl.tick().await;
    assert_eq!(spawns(&rig), 2);
    let on = TunnelStatus::On {
        iface: "en0".into(),
    };
    assert_eq!(rig.ctl.status(), on);
}
