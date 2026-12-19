//! A member crashes and comes back on a new port: the next dial to it must not wait for old routes.

use super::{HyperOpts, HyperTransport, CONNECT_LIMIT};
use crate::transport::net::addr::PeerAddr;
use crate::transport::net::contract::secret;
use crate::transport::net::contract::transport_cases::{echo_mismatches, spawn_echo};
use crate::transport::net::contract::STEP;
use crate::transport::net::transport::Transport;
use crate::transport::net_hyper::test_cluster::{cluster, Cluster};
use crate::transport::net_hyper::test_direct::{connect_within, serving, SVC};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::time::timeout;

const SLACK: Duration = Duration::from_secs(2);

/// Starts the member with the key of `seed` again, on a new port.
async fn come_back(cl: &Cluster, seed: u8) -> Arc<HyperTransport> {
    let opts = HyperOpts {
        bootstrap: Some(cl.bootstrap()),
        ..Default::default()
    };
    let node = HyperTransport::bind(secret(seed), opts)
        .await
        .expect("node came up again");
    node.serve(&[SVC]);
    node.wait_listen_outcome().await.expect("listen succeeded");
    node
}

/// One `connect` under `CONNECT_LIMIT` plus slack; returns the time it took.
async fn timed_connect(from: &HyperTransport, to: &PeerAddr) -> Duration {
    let started = Instant::now();
    let res = connect_within(from, to, CONNECT_LIMIT + SLACK).await;
    let took = started.elapsed();
    assert!(
        res.is_ok(),
        "connect failed after {took:?}: {:?}",
        res.err()
    );
    assert!(took <= CONNECT_LIMIT, "connect took {took:?}");
    eprintln!("connect took {took:?}");
    took
}

#[tokio::test]
async fn reaches_a_member_that_crashed_and_came_back_on_a_new_port() {
    // given: a live link to the member, then the member crashes
    let cl = cluster(3).await;
    let old = serving(&cl, 1).await;
    let dialer = serving(&cl, 2).await;
    let to = PeerAddr::new(old.me());
    let first = connect_within(&dialer, &to, CONNECT_LIMIT)
        .await
        .expect("first connection");
    let (_, theirs) = timeout(STEP, old.accept())
        .await
        .expect("accept deadline")
        .expect("incoming");
    let _echo = spawn_echo(theirs);
    assert!(echo_mismatches(&first, 1, 1024, STEP).await.is_empty());
    let old_port = old.local_port().await.expect("old port");
    old.crash().await;
    // when: it comes back on a new port
    let back = come_back(&cl, 1).await;
    let new_port = back.local_port().await.expect("new port");
    eprintln!("ports: old {old_port}, new {new_port}");
    assert_ne!(old_port, new_port);
    // then: three dials in a row reach it
    for _ in 0..3 {
        timed_connect(&dialer, &to).await;
        let (_, theirs) = timeout(STEP, back.accept())
            .await
            .expect("accept deadline")
            .expect("incoming");
        let _echo = spawn_echo(theirs);
    }
    let conn = connect_within(&dialer, &to, CONNECT_LIMIT)
        .await
        .expect("connection for the echo");
    let (_, theirs) = timeout(STEP, back.accept())
        .await
        .expect("accept deadline")
        .expect("incoming");
    let _echo = spawn_echo(theirs);
    assert!(echo_mismatches(&conn, 1, 4096, STEP).await.is_empty());
}

#[tokio::test]
async fn a_dial_during_the_outage_does_not_block_the_dial_after_return() {
    // given: a member that crashed
    let cl = cluster(3).await;
    let old = serving(&cl, 1).await;
    let dialer = serving(&cl, 2).await;
    let to = PeerAddr::new(old.me());
    let first = connect_within(&dialer, &to, CONNECT_LIMIT).await;
    assert!(first.is_ok(), "first connection");
    old.crash().await;
    // when: a dial during the outage fails
    let during = connect_within(&dialer, &to, CONNECT_LIMIT + SLACK).await;
    assert!(during.is_err(), "the dial to a crashed member succeeded");
    let back = come_back(&cl, 1).await;
    // then: the dial after the return succeeds in time
    timed_connect(&dialer, &to).await;
    drop(back);
}
