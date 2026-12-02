//! Closing the relay host: it waits for a relay that closes quickly and gives up on one that closes slowly.

use super::*;
use crate::transport::net_hyper::relay::test_stub::announced_host;
use std::sync::atomic::Ordering;
use tokio::time::Instant as TokioInstant;

const CLOSE_LIMIT: Duration = Duration::from_millis(1200);
#[tokio::test(start_paused = true)]
async fn close_gives_up_on_a_relay_that_closes_slowly() {
    // given: a host whose relay needs a minute to close
    let (host, closed) = announced_host(Duration::from_secs(60)).await;
    let begun = TokioInstant::now();
    // when
    host.close().await;
    // then: the close ends in time and the relay is not yet closed
    let took = begun.elapsed();
    assert!(took <= CLOSE_LIMIT, "close took {took:?}");
    assert!(!closed.load(Ordering::SeqCst));
}

#[tokio::test(start_paused = true)]
async fn close_waits_for_a_relay_that_closes_quickly() {
    // given: a host whose relay closes in 200 ms
    let (host, closed) = announced_host(Duration::from_millis(200)).await;
    // when
    host.close().await;
    // then: the relay finished closing before the host returned
    assert!(closed.load(Ordering::SeqCst));
}
