//! Real dials on a paused clock: slow punches give their slots to the next dial.

use super::dial_stages::{Rehearsal, MEMBER_ANSWERS};
use crate::transport::net::contract::pid;
use crate::transport::net_hyper::test_cluster::cluster;
use crate::transport::net_hyper::test_direct::serving;
use crate::transport::net_hyper::test_relay::{candidate, fixed_source, relay_on};
use std::time::Duration;

/// The member answers with a random NAT, then the punch finds no path.
const SLOW_AND_SILENT: Rehearsal = Rehearsal {
    firewall: 3,
    then_silent: true,
};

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
    // a slot is free after 5 + 8 s, then the ninth dial runs for 5 + 20 s
    assert_ninth(ninth_dial(true).await, 13 + 25);
}
