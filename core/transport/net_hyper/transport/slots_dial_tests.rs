//! Real dials on a paused clock: slow punches give their slots to the next dial, and the punch book limits
//! the punches of a dial that has a relay.

use super::dial_stages::{Rehearsal, ANSWERS_AFTER, MEMBER_ANSWERS};
use crate::transport::net::addr::PeerAddr;
use crate::transport::net::contract::pid;
use crate::transport::net::error::NetError;
use crate::transport::net::transport::Transport;
use crate::transport::net_hyper::test_cluster::{cluster, Cluster};
use crate::transport::net_hyper::test_direct::{serving, SVC};
use crate::transport::net_hyper::test_relay::{candidate, fixed_source, relay_on};
use crate::transport::net_hyper::HyperTransport;
use std::sync::Arc;
use std::time::Duration;
use tokio::time::{sleep, Instant};

/// The member answers with a random NAT, then the punch finds no path.
const SLOW_AND_SILENT: Rehearsal = Rehearsal {
    firewall: 3,
    then_silent: true,
};

/// A real member answers after a round trip, so the punch holds its place for less than the whole phase.
const ANSWER: Duration = Duration::from_millis(100);

/// Nine dials at once. How long the ninth one takes and the text of its error.
async fn ninth_dial(relayed: bool) -> (Duration, String) {
    let cl = cluster(3).await;
    let node = serving(&cl, 2).await;
    if relayed {
        let relay = relay_on(&cl).await;
        node.set_relay_source(Some(fixed_source(vec![candidate(pid(9), &relay)])));
    }
    tokio::time::pause();
    let started = tokio::time::Instant::now();
    let mut dials: Vec<_> = (20..29)
        .map(|n| {
            let dialer = node.dialer.clone();
            crate::node::output::spawn(MEMBER_ANSWERS.scope(SLOW_AND_SILENT, async move {
                let dialed = dialer.dial_with_path(pid(n)).await;
                let error = dialed.err().expect("a silent punch gives no path");
                (started.elapsed(), error.to_string())
            }))
        })
        .collect();
    let ninth = dials.pop().expect("nine dials");
    ninth.await.expect("the dial task")
}

fn assert_ninth((took, error): (Duration, String), secs: u64) {
    let want = Duration::from_secs(secs);
    let slack = Duration::from_millis(100);
    assert!(
        took >= want && took < want + slack,
        "took {took:?}: {error}"
    );
    assert!(error.contains("the member answered in "), "{error}");
}

#[tokio::test]
async fn ninth_dial_starts_when_a_slow_one_gives_its_slot() {
    // a slot is free at the 10th second, then the ninth dial runs for 20 s
    assert_ninth(ninth_dial(false).await, 10 + 20);
}

#[tokio::test]
async fn ninth_dial_through_a_relay_starts_when_the_relay_phase_is_extended() {
    // a slot is free after 13 s, then the ninth dial runs for 20 s
    assert_ninth(ninth_dial(true).await, 13 + 20);
}

/// Nine `connect` calls at once with a relay: the limit of `connect` includes the wait for a slot.
#[tokio::test]
async fn ninth_connect_is_not_cut_by_the_wait() {
    let (_cl, node, _relay) = with_relay().await;
    tokio::time::pause();
    let started = Instant::now();
    let mut dials: Vec<_> = (20..29)
        .map(|n| {
            let node = node.clone();
            crate::node::output::spawn(MEMBER_ANSWERS.scope(SLOW_AND_SILENT, async move {
                let dialed = node.connect(&PeerAddr::new(pid(n)), SVC).await;
                let error = dialed.err().expect("a silent punch gives no path");
                (started.elapsed(), error.to_string())
            }))
        })
        .collect();
    let ninth = dials.pop().expect("nine dials");
    assert_ninth(ninth.await.expect("the dial task"), 13 + 20);
}

/// A node that knows one relay, its cluster and the relay.
async fn with_relay() -> (Cluster, Arc<HyperTransport>, impl Sized) {
    let cl = cluster(3).await;
    let node = serving(&cl, 2).await;
    let relay = relay_on(&cl).await;
    node.set_relay_source(Some(fixed_source(vec![candidate(pid(9), &relay)])));
    (cl, node, relay)
}

#[tokio::test]
async fn the_direct_phase_does_not_keep_the_relay_phase_from_punching() {
    let (_cl, node, _relay) = with_relay().await;
    let book = node.punch_book();
    tokio::time::pause();
    let started = Instant::now();
    let dialer = node.dialer.clone();
    let dial = crate::node::output::spawn(ANSWERS_AFTER.scope(
        ANSWER,
        MEMBER_ANSWERS.scope(SLOW_AND_SILENT, async move {
            assert!(dialer.dial_with_path(pid(7)).await.is_err());
            started.elapsed()
        }),
    ));
    sleep(Duration::from_secs(2)).await;
    assert!(!book.is_free_for_tests(pid(7)), "the relay phase, early on");
    sleep(Duration::from_secs(5)).await;
    assert!(!book.is_free_for_tests(pid(7)), "the relay phase");
    let took = dial.await.expect("the dial task");
    assert_eq!(took.as_secs(), 20, "{took:?}");
    assert!(
        book.is_free_for_tests(pid(7)),
        "the failed dial left a pause"
    );
}

#[tokio::test]
async fn a_silent_dial_with_a_handover_does_not_grow_the_pause() {
    // given: the direct phase leaves a random NAT to the relay phase, and no phase finds a path
    let (_cl, node, _relay) = with_relay().await;
    let book = node.punch_book();
    tokio::time::pause();
    let dialer = node.dialer.clone();
    let dial = crate::node::output::spawn(ANSWERS_AFTER.scope(
        ANSWER,
        MEMBER_ANSWERS.scope(SLOW_AND_SILENT, async move {
            assert!(dialer.dial_with_path(pid(7)).await.is_err());
        }),
    ));
    // when
    dial.await.expect("the dial task");
    // then: no pause, and the next long punch starts the first pause of 60 s
    assert!(
        book.is_free_for_tests(pid(7)),
        "the failed dial left a pause"
    );
    book.pause_for_tests(pid(7));
    sleep(Duration::from_secs(61)).await;
    assert!(book.is_free_for_tests(pid(7)), "the pause grew");
}

#[tokio::test]
async fn a_dial_without_a_relay_does_not_use_the_punch_book() {
    let cl = cluster(3).await;
    let node = serving(&cl, 2).await;
    let book = node.punch_book();
    tokio::time::pause();
    let dialer = node.dialer.clone();
    let dial = crate::node::output::spawn(MEMBER_ANSWERS.scope(SLOW_AND_SILENT, async move {
        assert!(dialer.dial_with_path(pid(7)).await.is_err());
    }));
    sleep(Duration::from_secs(2)).await;
    assert!(book.is_free_for_tests(pid(7)));
    dial.await.expect("the dial task");
}

#[tokio::test]
async fn a_failed_relayed_dial_ends_the_pause() {
    let (_cl, node, _relay) = with_relay().await;
    let book = node.punch_book();
    book.pause_for_tests(pid(7));
    assert!(node.dialer.dial_with_path(pid(7)).await.is_err());
    assert!(book.is_free_for_tests(pid(7)));
}

#[tokio::test]
async fn a_dial_that_ends_on_close_keeps_the_pause() {
    let (_cl, node, _relay) = with_relay().await;
    let book = node.punch_book();
    book.pause_for_tests(pid(7));
    node.close().await;
    let error = node.dialer.dial_with_path(pid(7)).await.err();
    assert!(matches!(error, Some(NetError::Closed)), "{error:?}");
    assert!(!book.is_free_for_tests(pid(7)));
}

#[tokio::test]
async fn a_direct_dial_is_noted() {
    let cl = cluster(3).await;
    let (server, node) = (serving(&cl, 1).await, serving(&cl, 2).await);
    let book = node.punch_book();
    book.pause_for_tests(server.me());
    let dialed = node.dialer.dial_with_path(server.me()).await;
    assert!(dialed.is_ok());
    assert!(book.is_free_for_tests(server.me()));
}
