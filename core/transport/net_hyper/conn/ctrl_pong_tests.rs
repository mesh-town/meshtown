//! A `Ping` gets a `Pong`, but only one `Pong` waits in the send queue at a time.

use super::tests::state_with;
use super::*;
use crate::transport::net::idle::IdleSwitch;
use std::time::Duration;
use tokio::io::DuplexStream;

fn ping(core: &HyperSessionState) -> bool {
    on_read_outcome(core, Some(Ok(Ctrl::Ping)))
}

/// Reads frames until a `Pong` arrives.
async fn next_pong(peer: &mut DuplexStream) {
    let read = async { while !matches!(read_ctrl(peer).await.unwrap(), Ctrl::Pong) {} };
    timeout(Duration::from_secs(2), read)
        .await
        .expect("no Pong arrived");
}

/// A running write loop over a stream that holds `room` bytes until the peer reads.
fn writing(room: usize) -> (Arc<HyperSessionState>, DuplexStream) {
    let (out, out_rx) = mpsc::unbounded_channel();
    let core = state_with(out, &IdleSwitch::new());
    let (mine, peer) = tokio::io::duplex(room);
    let stream: CtrlStream = Box::new(mine);
    let (_r, w) = tokio::io::split(stream);
    crate::transport::net::task_label::spawn(write_loop(core.clone(), w, out_rx));
    (core, peer)
}

#[tokio::test]
async fn ping_flood_keeps_one_pending_pong() {
    let (out, mut queue) = mpsc::unbounded_channel();
    let core = state_with(out, &IdleSwitch::new());
    for _ in 0..10_000 {
        assert!(ping(&core));
    }
    assert!(matches!(queue.try_recv(), Ok(Ctrl::Pong)));
    assert!(queue.try_recv().is_err(), "a second Pong waits");
}

#[tokio::test]
async fn ping_after_the_pong_gets_its_own_pong() {
    let (core, mut peer) = writing(1024);
    for _ in 0..3 {
        assert!(ping(&core));
        next_pong(&mut peer).await;
    }
}

#[tokio::test]
async fn ping_during_the_write_of_a_pong_gets_its_own_pong() {
    let (core, mut peer) = writing(1);
    // A frame of one byte fills the stream.
    assert!(core.send(Ctrl::Ping));
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(ping(&core));
    // The write loop takes the `Pong` and stops in the write: nobody reads yet.
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(ping(&core));
    next_pong(&mut peer).await;
    next_pong(&mut peer).await;
}

#[tokio::test]
async fn ping_on_a_closed_queue_ends_the_loop() {
    let (out, queue) = mpsc::unbounded_channel();
    let core = state_with(out, &IdleSwitch::new());
    assert!(ping(&core));
    drop(queue);
    assert!(!ping(&core), "a Pong waits, but the queue is closed");
    core.pong_queued.store(false, Ordering::SeqCst);
    assert!(!ping(&core));
}
