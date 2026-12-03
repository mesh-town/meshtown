//! Closing a node that holds a live link to a peer: it must end quickly, with and without a relay host.

use super::*;
use crate::transport::net_hyper::relay::test_stub::announced_host;
use crate::transport::net_hyper::test_cluster::cluster;
use crate::transport::net_hyper::test_direct::{
    connect_within, direct_addr, isolated, serving, SVC,
};
use crate::transport::net_hyper::test_relay::admit_all;
use tokio::time::timeout;

const CLOSE_LIMIT: Duration = Duration::from_secs(2);
const RELAY_CLOSE_LIMIT: Duration = Duration::from_millis(1500);
const CONNECT_WITHIN: Duration = Duration::from_secs(10);

#[tokio::test]
async fn close_with_a_live_peer_link_ends_within_two_seconds() {
    // given: A holds a connection to B
    let cl = cluster(3).await;
    let a = serving(&cl, 1).await;
    let b = serving(&cl, 2).await;
    let to_b = direct_addr(&b).await;
    let _link = connect_within(&a, &to_b, CONNECT_WITHIN)
        .await
        .expect("A connected to B");
    // when
    let closed = timeout(CLOSE_LIMIT, a.close()).await;
    // then
    assert!(
        closed.is_ok(),
        "close did not finish within {CLOSE_LIMIT:?}"
    );
    b.close().await;
}

// A multi-thread runtime lets the time limit fire even if the close blocks a worker.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn close_with_a_running_relay_host_ends_within_two_seconds() {
    // given: A runs an announced relay and holds a direct connection to B
    let cl = cluster(3).await;
    let a = serving(&cl, 1).await;
    let b = isolated(2).await;
    b.serve(&[SVC]);
    a.node.set_adaptive(true).await.expect("adaptive mode on");
    let mut adverts = a.serve_relay(admit_all());
    let to_b = direct_addr(&b).await;
    let _link = connect_within(&a, &to_b, CONNECT_WITHIN)
        .await
        .expect("A connected to B");
    let announced = timeout(CONNECT_WITHIN, adverts.wait_for(|advert| advert.is_some())).await;
    assert!(
        matches!(announced, Ok(Ok(_))),
        "the relay did not start: {announced:?}"
    );
    drop(announced);
    // when
    let closed = timeout(CLOSE_LIMIT, a.close()).await;
    // then
    assert!(
        closed.is_ok(),
        "close did not finish within {CLOSE_LIMIT:?}"
    );
    b.close().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn close_with_a_running_relay_host_ends_within_1500_ms() {
    // given: A runs an announced relay and holds a direct connection to B
    let cl = cluster(3).await;
    let a = serving(&cl, 1).await;
    let b = isolated(2).await;
    b.serve(&[SVC]);
    a.node.set_adaptive(true).await.expect("adaptive mode on");
    let mut adverts = a.serve_relay(admit_all());
    let to_b = direct_addr(&b).await;
    let _link = connect_within(&a, &to_b, CONNECT_WITHIN)
        .await
        .expect("A connected to B");
    let announced = timeout(CONNECT_WITHIN, adverts.wait_for(|advert| advert.is_some())).await;
    assert!(
        matches!(announced, Ok(Ok(_))),
        "the relay did not start: {announced:?}"
    );
    drop(announced);
    // when
    let closed = timeout(RELAY_CLOSE_LIMIT, a.close()).await;
    // then
    assert!(
        closed.is_ok(),
        "close did not finish within {RELAY_CLOSE_LIMIT:?}"
    );
    b.close().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn close_with_a_slow_relay_ends_within_two_seconds() {
    // given: A holds a link to B and runs a relay host whose relay needs a minute to close
    let cl = cluster(3).await;
    let a = serving(&cl, 1).await;
    let b = serving(&cl, 2).await;
    let to_b = direct_addr(&b).await;
    let _link = connect_within(&a, &to_b, CONNECT_WITHIN)
        .await
        .expect("A connected to B");
    let (host, _closed) = announced_host(Duration::from_secs(60)).await;
    *a.host_slot() = Some(host);
    // when
    let closed = timeout(CLOSE_LIMIT, a.close()).await;
    // then
    assert!(
        closed.is_ok(),
        "close did not finish within {CLOSE_LIMIT:?}"
    );
    b.close().await;
}
