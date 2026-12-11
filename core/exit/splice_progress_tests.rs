//! Tests of `Counted` and `wait_second_half` (`splice_progress.rs`).

use super::*;
use crate::exit::windowed_copy::stub::{ack_writer, AckMode};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::time::{sleep, timeout, Instant};

const SEC: Duration = Duration::from_secs(1);

#[tokio::test]
async fn counted_adds_only_accepted_bytes() {
    // given: a writer that accepts at most 4 bytes in total
    let (inner, _peer) = tokio::io::duplex(4);
    let progress = Progress::default();
    let mut counted = Counted::new(inner, progress.clone());

    // when: 10 bytes are offered once (a partial write)
    let accepted = counted.write(&[1u8; 10]).await.expect("write");

    // then: only the accepted ones are counted
    assert_eq!(accepted, 4);
    assert_eq!(progress.seen(), 4);
}

#[tokio::test(start_paused = true)]
async fn wait_second_half_returns_zero_when_nothing_moves() {
    // given: a task that never ends and a progress that never changes
    let mut task: JoinHandle<u64> = crate::node::output::spawn(std::future::pending());

    // when: waiting after a closed half with traffic
    let got = wait_second_half(&mut task, &Progress::default(), 1).await;

    // then: zero, and the task is left to the caller to abort
    assert_eq!(got, 0);
    task.abort();
}

#[tokio::test(start_paused = true)]
async fn stalled_write_fails_after_the_limit() {
    // given: a full writer whose peer never reads
    let (inner, _peer) = tokio::io::duplex(4);
    let mut counted = Counted::new(inner, Progress::default());
    counted.write_all(&[1u8; 4]).await.expect("fill");

    // when: one more write is offered
    let start = Instant::now();
    let failed = timeout(WRITE_STALL_LIMIT * 2, counted.write(&[1u8; 1]))
        .await
        .expect("the stalled write must not hang");

    // then: it fails with `TimedOut` within a second after the limit
    let err = failed.expect_err("write must fail");
    assert_eq!(err.kind(), io::ErrorKind::TimedOut);
    let waited = start.elapsed();
    assert!(waited >= WRITE_STALL_LIMIT, "too early: {waited:?}");
    assert!(waited <= WRITE_STALL_LIMIT + SEC, "too late: {waited:?}");
}

#[tokio::test(start_paused = true)]
async fn moving_write_is_not_cut() {
    // given: a peer that takes one byte every `LIMIT - 1 s`
    let (inner, mut peer) = tokio::io::duplex(1);
    let mut counted = Counted::new(inner, Progress::default());
    let reader = crate::node::output::spawn(async move {
        let mut byte = [0u8; 1];
        while peer.read_exact(&mut byte).await.is_ok() {
            sleep(WRITE_STALL_LIMIT - SEC).await;
        }
    });

    // when: the write lasts more than three limits
    let start = Instant::now();
    let done = counted.write_all(&[1u8; 6]).await;

    // then: it ends without an error
    done.expect("a moving write must not be cut");
    assert!(start.elapsed() >= WRITE_STALL_LIMIT * 3);
    drop(counted);
    reader.await.expect("reader");
}

#[tokio::test(start_paused = true)]
async fn flush_waiting_for_acks_is_not_cut() {
    // given: a writer whose flush waits for acknowledgements
    let (writer, handle) = ack_writer(AckMode::Manual);
    let mut counted = Counted::new(writer, Progress::default());
    counted.write_all(&[1u8; 8]).await.expect("write");

    // when: the flush waits three limits without an ack
    let waiting = timeout(WRITE_STALL_LIMIT * 3, counted.flush()).await;

    // then: it is still pending, and ends with `Ok` after the ack
    assert!(waiting.is_err(), "flush must keep waiting");
    handle.ack_all();
    counted.flush().await.expect("flush after the ack");
}

#[tokio::test(start_paused = true)]
async fn idle_writer_keeps_no_clock() {
    // given: a writer with room that is idle for three limits
    let (inner, _peer) = tokio::io::duplex(64);
    let mut counted = Counted::new(inner, Progress::default());
    counted.write_all(&[1u8; 4]).await.expect("first write");

    // when: it is used again after the idle time
    sleep(WRITE_STALL_LIMIT * 3).await;

    // then: the second write is accepted
    counted.write_all(&[2u8; 4]).await.expect("second write");
}

#[tokio::test(start_paused = true)]
async fn write_after_idle_gets_a_full_limit() {
    // given: a full writer that was idle for three limits after its last accepted byte
    let (inner, mut peer) = tokio::io::duplex(4);
    let mut counted = Counted::new(inner, Progress::default());
    counted.write_all(&[1u8; 4]).await.expect("fill");
    sleep(WRITE_STALL_LIMIT * 3).await;

    // when: the next write waits one second short of the limit before the peer reads
    let reader = crate::node::output::spawn(async move {
        sleep(WRITE_STALL_LIMIT - SEC).await;
        let mut byte = [0u8; 1];
        peer.read_exact(&mut byte).await.expect("read");
        peer
    });
    let written = timeout(WRITE_STALL_LIMIT * 2, counted.write(&[2u8; 1]))
        .await
        .expect("the write must not hang");

    // then: it is accepted, not cut
    assert_eq!(written.expect("an idle time must not count as a stall"), 1);
    drop(reader.await.expect("reader"));
}
