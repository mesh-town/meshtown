//! Tests of the wake-up sources of the main loop: the relay signal ends in `Wake::RelayAdded`, a heard
//! id in `Wake::Heard`.

use super::*;
use crate::transport::net::idle;
use std::time::Duration;
use tokio::sync::watch;
use tokio::time::{interval_at, timeout};

/// Wakers with live empty channels and timers that fire in one hour; the senders stay alive in the tuple.
type Held = (
    mpsc::Sender<PeerAddr>,
    mpsc::UnboundedSender<MemberEvent>,
    mpsc::UnboundedSender<DialFailed>,
    watch::Sender<u64>,
    mpsc::Sender<String>,
);

fn wakers(relays_rx: watch::Receiver<u64>) -> (Wakers, Held) {
    let (found_tx, found_rx) = mpsc::channel(1);
    let (events_tx, events_rx) = mpsc::unbounded_channel();
    let (failed_tx, failed_rx) = mpsc::unbounded_channel();
    let (allowed_tx, allowed_rx) = watch::channel(0u64);
    let (heard_tx, heard_rx) = mpsc::channel(1);
    let hour = Duration::from_secs(3600);
    let timer = || interval_at(Instant::now() + hour, hour);
    let wakers = Wakers {
        found_rx,
        events_rx,
        failed_rx,
        allowed_rx,
        relays_rx,
        heard_rx,
        hello_interval: timer(),
        hello_wait: BeatWait::process(),
        status_interval: timer(),
        prune_interval: timer(),
    };
    (
        wakers,
        (found_tx, events_tx, failed_tx, allowed_tx, heard_tx),
    )
}

#[tokio::test]
async fn relay_signal_wakes_the_loop_as_relay_added() {
    // given: all sources are quiet
    let (tx, rx) = watch::channel(0u64);
    let (mut wakers, _held) = wakers(rx);
    // when: the relay watch signals
    tx.send_modify(|n| *n += 1);
    // then: the loop wakes as `RelayAdded`
    let wake = timeout(Duration::from_secs(1), wakers.next(None)).await;
    assert!(matches!(wake, Ok(Wake::RelayAdded)));
    // when: the sender goes away
    drop(tx);
    // then: nothing wakes the loop
    let wake = timeout(Duration::from_millis(200), wakers.next(None)).await;
    assert!(wake.is_err(), "a closed relay channel woke the loop");
}

#[tokio::test]
async fn heard_id_wakes_the_loop() {
    // given: all sources are quiet
    let (_tx, rx) = watch::channel(0u64);
    let (mut wakers, held) = wakers(rx);
    // when: the author of a hello is reported
    held.4.try_send("0123456789".to_string()).expect("room");
    // then: the loop wakes with that id
    let wake = timeout(Duration::from_secs(1), wakers.next(None)).await;
    assert!(matches!(wake, Ok(Wake::Heard(id)) if id == "0123456789"));
}

#[tokio::test]
async fn closed_heard_channel_stays_silent() {
    // given: the sender of heard ids is gone
    let (_tx, rx) = watch::channel(0u64);
    let (mut wakers, held) = wakers(rx);
    drop(held.4);
    // then: nothing wakes the loop
    let wake = timeout(Duration::from_millis(200), wakers.next(None)).await;
    assert!(wake.is_err(), "a closed heard channel woke the loop");
}

/// Puts this process into idle mode: it beats now and then every 20 s. `timer` starts a 30 s period.
fn idle_wakers(timer: impl FnOnce(&mut Wakers, Interval)) -> (Wakers, Held, watch::Sender<u64>) {
    let (tx, rx) = watch::channel(0u64);
    let (mut wakers, held) = wakers(rx);
    idle::process().set(true);
    let period = Duration::from_secs(30);
    timer(&mut wakers, interval_at(Instant::now() + period, period));
    (wakers, held, tx)
}

#[tokio::test(start_paused = true)]
async fn hello_tick_waits_for_the_beat_in_idle_mode() {
    let (mut wakers, _held, _tx) = idle_wakers(|w, t| w.hello_interval = t);
    let start = Instant::now();
    assert!(matches!(wakers.next(None).await, Wake::HelloTick));
    assert_eq!(start.elapsed(), Duration::from_secs(40));
    idle::process().set(false);
}

#[tokio::test(start_paused = true)]
async fn status_tick_does_not_wait_for_the_beat() {
    let (mut wakers, _held, _tx) = idle_wakers(|w, t| w.status_interval = t);
    let start = Instant::now();
    assert!(matches!(wakers.next(None).await, Wake::StatusTick));
    assert_eq!(start.elapsed(), Duration::from_secs(30));
    idle::process().set(false);
}

#[tokio::test(start_paused = true)]
async fn hello_tick_survives_other_wakes() {
    // given: the hello period ended and the beat did not come yet
    let (mut wakers, held, _tx) = idle_wakers(|w, t| w.hello_interval = t);
    let start = Instant::now();
    let early = timeout(Duration::from_secs(35), wakers.next(None)).await;
    assert!(early.is_err(), "nothing wakes before the beat");
    // when: another source wakes the loop
    held.4.try_send("0123456789".to_string()).expect("room");
    assert!(matches!(wakers.next(None).await, Wake::Heard(_)));
    // then: the hello tick still comes on the beat
    assert!(matches!(wakers.next(None).await, Wake::HelloTick));
    assert_eq!(start.elapsed(), Duration::from_secs(40));
    idle::process().set(false);
}
