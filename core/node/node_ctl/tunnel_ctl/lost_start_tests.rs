//! A service that restarts while the tunnel starts ends the wait at once and is started again, a few times at most.

use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

use super::actor::actor;
use super::fakes::Rig;
use super::TunnelStatus;
use crate::tunnel::client::Reply;
use crate::tunnel::elevate::FakeElevate;

fn off() -> Reply {
    Reply {
        state: "off".into(),
        iface: String::new(),
        reason: String::new(),
        proto: 0,
    }
}

fn rig(name: &str) -> Rig {
    Rig::new(name, FakeElevate::default(), Ok("en0".into()))
}

fn say_off(rig: &Rig, times: usize) {
    let mut queue = rig.link.queued.lock().unwrap();
    for _ in 0..times {
        queue.push_back(off());
    }
}

fn spawns(rig: &Rig) -> usize {
    rig.events().iter().filter(|e| *e == "spawn").count()
}

fn is_lost(status: TunnelStatus) -> bool {
    matches!(status, TunnelStatus::Error(why) if why.contains("stopped answering"))
}

fn on() -> TunnelStatus {
    TunnelStatus::On {
        iface: "en0".into(),
    }
}

#[tokio::test(start_paused = true)]
async fn a_service_restarted_during_the_start_ends_the_wait() {
    let rig = rig("lost-start-ends");
    say_off(&rig, 1);
    let begun = tokio::time::Instant::now();
    rig.ctl.enable().await;
    assert!(
        begun.elapsed() < Duration::from_secs(10),
        "{:?}",
        begun.elapsed()
    );
    assert!(is_lost(rig.ctl.status()), "{:?}", rig.ctl.status());
}

#[tokio::test(start_paused = true)]
async fn a_service_restarted_during_the_start_starts_again_on_the_next_tick() {
    let rig = rig("lost-start-again");
    say_off(&rig, 1);
    rig.ctl.enable().await;
    rig.link.answers.store(true, Ordering::SeqCst);
    rig.ctl.tick().await;
    assert_eq!(rig.ctl.status(), on());
    assert_eq!(spawns(&rig), 2);
}

#[tokio::test(start_paused = true)]
async fn a_service_restarted_during_the_start_waits_for_its_answer() {
    let rig = rig("lost-start-silent");
    say_off(&rig, 1);
    rig.ctl.enable().await;
    for _ in 0..5 {
        rig.ctl.tick().await;
    }
    assert_eq!(spawns(&rig), 1);
}

#[tokio::test(start_paused = true)]
async fn a_service_restarted_during_the_start_gives_up_after_three_in_a_row() {
    let rig = rig("lost-start-limit");
    say_off(&rig, 10);
    rig.link.answers.store(true, Ordering::SeqCst);
    rig.ctl.enable().await;
    for _ in 0..10 {
        rig.ctl.tick().await;
    }
    // The first start and three starts again.
    assert_eq!(spawns(&rig), 4);
    assert!(is_lost(rig.ctl.status()), "{:?}", rig.ctl.status());
}

#[tokio::test(start_paused = true)]
async fn a_good_start_clears_the_count() {
    let rig = rig("lost-start-clear");
    say_off(&rig, 2);
    rig.link.answers.store(true, Ordering::SeqCst);
    rig.ctl.enable().await;
    rig.ctl.tick().await;
    rig.ctl.tick().await;
    assert_eq!(rig.ctl.status(), on());
    assert_eq!(rig.ctl.lock().restarts, 0);
}

#[tokio::test(start_paused = true)]
async fn a_new_wish_clears_the_count() {
    let rig = rig("lost-start-wish");
    say_off(&rig, 4);
    rig.link.answers.store(true, Ordering::SeqCst);
    let queue = rig.link.queued.clone();
    let ctl = Arc::new(rig.ctl);
    let (handle, run) = actor(ctl.clone(), false);
    crate::node::output::spawn(run);
    handle.wish(true);
    tokio::time::sleep(Duration::from_secs(120)).await;
    assert!(is_lost(ctl.status()), "{:?}", ctl.status());
    // One more loss after a new wish: the count started again, so the next start is made.
    queue.lock().unwrap().push_back(off());
    handle.wish(false);
    handle.wish(true);
    tokio::time::sleep(Duration::from_secs(120)).await;
    assert_eq!(ctl.status(), on());
}
