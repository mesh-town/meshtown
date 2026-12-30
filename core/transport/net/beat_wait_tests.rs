//! `BeatWait`: the timer alone on an awake node, the timer and then the beat on an idle node.

use super::*;
use std::future::pending;
use std::time::Duration;
use tokio::time::{sleep, timeout, Instant};

const fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

/// An idle switch that is on: it beats at 0 s and then every 20 s.
fn idle_switch() -> IdleSwitch {
    let idle = IdleSwitch::new();
    idle.set(true);
    idle
}

/// Runs `due` with a timer of `timer` seconds; returns how long it took.
async fn run(wait: &mut BeatWait, timer: u64) -> Duration {
    let start = Instant::now();
    timeout(secs(1000), wait.due(sleep(secs(timer))))
        .await
        .expect("the wait ends");
    start.elapsed()
}

#[tokio::test(start_paused = true)]
async fn awake_node_waits_only_for_the_timer() {
    let idle = IdleSwitch::new();
    let mut wait = BeatWait::new(&idle);
    assert_eq!(run(&mut wait, 30).await, secs(30));
    assert_eq!(run(&mut wait, 25).await, secs(25));
}

#[tokio::test(start_paused = true)]
async fn idle_node_waits_for_the_next_beat() {
    let idle = idle_switch();
    let mut wait = BeatWait::new(&idle);
    assert_eq!(run(&mut wait, 30).await, secs(40));
}

#[tokio::test(start_paused = true)]
async fn beat_before_the_timer_does_not_count() {
    let idle = idle_switch();
    let mut wait = BeatWait::new(&idle);
    assert_eq!(run(&mut wait, 50).await, secs(60));
}

#[tokio::test(start_paused = true)]
async fn end_of_idle_mode_ends_the_wait() {
    let idle = idle_switch();
    let mut wait = BeatWait::new(&idle);
    let start = Instant::now();
    let wake = async {
        sleep(secs(10)).await;
        idle.set(false);
    };
    tokio::join!(run(&mut wait, 5), wake);
    assert_eq!(start.elapsed(), secs(10));
}

#[tokio::test(start_paused = true)]
async fn cancelled_wait_keeps_the_timer_result() {
    let idle = idle_switch();
    let mut wait = BeatWait::new(&idle);
    let start = Instant::now();
    assert!(timeout(secs(35), wait.due(sleep(secs(30)))).await.is_err());
    // the next call gets a timer that never ends
    timeout(secs(100), wait.due(pending()))
        .await
        .expect("the timer is not waited for again");
    assert_eq!(start.elapsed(), secs(40));
}

#[tokio::test(start_paused = true)]
async fn beat_between_two_calls_is_not_lost() {
    let idle = idle_switch();
    let mut wait = BeatWait::new(&idle);
    assert!(timeout(secs(35), wait.due(sleep(secs(30)))).await.is_err());
    sleep(secs(10)).await;
    let start = Instant::now();
    timeout(secs(100), wait.due(pending()))
        .await
        .expect("the wait ends");
    assert_eq!(start.elapsed(), Duration::ZERO);
}
