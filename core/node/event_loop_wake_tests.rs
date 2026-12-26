//! Tests of the wake-up sources of the main loop: the relay signal ends in `Wake::RelayAdded`, a heard
//! id in `Wake::Heard`.

use super::*;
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
