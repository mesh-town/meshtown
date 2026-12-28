use super::*;
use std::cell::Cell;
use tokio::task::yield_now;
use tokio::time::{advance, timeout};

thread_local! {
    static START: Cell<Option<Instant>> = const { Cell::new(None) };
    static ASLEEP: Cell<Duration> = const { Cell::new(Duration::ZERO) };
}

/// The awake time of tokio plus the time asleep.
fn test_clock() -> Duration {
    let start = START.get().expect("`switch` sets the start");
    start.elapsed() + ASLEEP.get()
}

fn switch() -> IdleSwitch {
    START.set(Some(Instant::now()));
    ASLEEP.set(Duration::ZERO);
    IdleSwitch::with_clock(test_clock)
}

const fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

/// Lets the beat task run. The clock of tokio does not move.
async fn settle() {
    for _ in 0..5 {
        yield_now().await;
    }
}

/// The device is asleep: the clock of tokio stands.
fn asleep(n: u64) {
    ASLEEP.set(ASLEEP.get() + secs(n));
}

async fn awake(n: u64) {
    settle().await;
    advance(secs(n)).await;
    settle().await;
}

/// A switch in idle mode, after its entry beat.
async fn idle_switch() -> (IdleSwitch, watch::Receiver<u64>) {
    let switch = switch();
    let mut beat = switch.beat();
    switch.set(true);
    settle().await;
    beat.mark_unchanged();
    (switch, beat)
}

/// The number of beats since the entry beat.
fn beats(beat: &watch::Receiver<u64>) -> u64 {
    *beat.borrow() - 1
}

#[tokio::test(start_paused = true)]
async fn wake_after_a_sleep_beats_at_once() {
    let (switch, beat) = idle_switch().await;
    let before = Instant::now();
    asleep(28);
    assert!(switch.wake());
    settle().await;
    assert_eq!(beats(&beat), 1);
    assert_eq!(Instant::now(), before);
}

#[tokio::test(start_paused = true)]
async fn short_wakes_keep_the_beat() {
    let (switch, beat) = idle_switch().await;
    for n in 1..=6 {
        asleep(28);
        switch.wake();
        awake(3).await;
        assert_eq!(beats(&beat), n);
    }
}

#[tokio::test(start_paused = true)]
async fn wake_soon_after_a_beat_is_silent() {
    let (switch, beat) = idle_switch().await;
    asleep(16);
    awake(3).await;
    switch.wake();
    settle().await;
    assert_eq!(beats(&beat), 0);
    awake(16).await;
    assert_eq!(beats(&beat), 0);
    awake(2).await;
    assert_eq!(beats(&beat), 1, "the period did not move");
}

#[tokio::test(start_paused = true)]
async fn wake_at_exactly_20s_beats() {
    let (switch, beat) = idle_switch().await;
    asleep(20);
    switch.wake();
    settle().await;
    assert_eq!(beats(&beat), 1);
}

#[tokio::test(start_paused = true)]
async fn a_wake_beat_starts_a_new_period() {
    let (switch, beat) = idle_switch().await;
    awake(5).await;
    asleep(28);
    switch.wake();
    settle().await;
    awake(19).await;
    assert_eq!(beats(&beat), 1);
    awake(2).await;
    assert_eq!(beats(&beat), 2);
}

#[tokio::test(start_paused = true)]
async fn a_timer_beat_counts_for_wake() {
    let (switch, beat) = idle_switch().await;
    awake(21).await;
    assert_eq!(beats(&beat), 1);
    switch.wake();
    settle().await;
    assert_eq!(beats(&beat), 1);
}

#[tokio::test(start_paused = true)]
async fn two_wakes_give_one_beat() {
    let (switch, beat) = idle_switch().await;
    asleep(28);
    switch.wake();
    switch.wake();
    settle().await;
    assert_eq!(beats(&beat), 1);
}

#[tokio::test(start_paused = true)]
async fn wake_in_normal_mode_is_silent() {
    let switch = switch();
    let beat = switch.beat();
    assert!(!switch.wake());
    settle().await;
    assert_eq!(*beat.borrow(), 0);
    switch.set(true);
    // A kept signal would give a beat after this sleep.
    asleep(28);
    settle().await;
    assert_eq!(*beat.borrow(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_stale_wake_gives_no_beat() {
    let (switch, beat) = idle_switch().await;
    asleep(28);
    switch.wake();
    switch.set(false);
    switch.set(true);
    settle().await;
    assert_eq!(beats(&beat), 1, "two entry beats and no more");
}

#[tokio::test(start_paused = true)]
async fn a_wake_beat_reaches_the_link() {
    let switch = switch();
    switch.set(true);
    let mode = watch::Sender::new(LinkMode::IdleHere { peer_aware: true });
    let watch = IdleWatch {
        mode: mode.subscribe(),
        beat: switch.beat(),
    };
    let mut keep = Keepalive::new(watch, secs(5));
    settle().await;
    let before = Instant::now();
    asleep(28);
    switch.wake();
    assert!(timeout(secs(1), keep.due()).await.is_ok());
    assert_eq!(Instant::now(), before);
}
