//! A direct phase that punches slowly hands the punch place to the relay phase. The test reads what the filter
//! of each phase answered, so it does not depend on the path that a loopback dial takes.

use super::dial_stages::{Rehearsal, FILTER_SAID, MEMBER_ANSWERS};
use super::*;
use crate::transport::net::contract::pid;
use crate::transport::net_hyper::test_cluster::{cluster_on, lan_address};
use crate::transport::net_hyper::test_direct::{becomes, serving};
use crate::transport::net_hyper::test_relay::{candidate, fixed_source, relay_on};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::time::Instant;

#[tokio::test]
async fn relay_phase_gets_the_place_of_a_slow_direct_phase() {
    // given: A knows a relay of a member, and every punch of A meets a random NAT and finds no path
    let cl = cluster_on(&lan_address(), 4).await;
    let (a, b) = (serving(&cl, 1).await, serving(&cl, 2).await);
    let relay = relay_on(&cl).await;
    a.set_relay_source(Some(fixed_source(vec![candidate(pid(10), &relay)])));
    let book = a.punch_book();
    let said = Arc::new(Mutex::new(Vec::new()));
    let rehearsal = Rehearsal {
        firewall: 3,
        then_silent: true,
    };
    // when
    let started = Instant::now();
    let (dialer, to) = (a.clone(), b.me());
    let dial =
        crate::transport::net::task_label::spawn(FILTER_SAID.scope(said.clone(), async move {
            let dial = dialer.dialer.dial_with_path(to);
            MEMBER_ANSWERS.scope(rehearsal, dial).await.map(drop)
        }));
    // then: the direct phase has the place
    let count = || said.lock().unwrap().len();
    assert!(becomes(RELAY_DELAY, || count() == 1).await, "no punch");
    assert!(!book.is_free_for_tests(b.me()), "nothing holds the place");
    // then: the relay phase gets it at the delay
    assert!(
        becomes(RELAY_DELAY * 2, || count() == 2).await,
        "no relay phase"
    );
    assert!(started.elapsed() >= RELAY_DELAY);
    assert!(started.elapsed() < DIRECT_LIMIT, "the handover came late");
    assert_eq!(*said.lock().unwrap(), [true, true], "a phase was refused");
    assert!(!book.is_free_for_tests(b.me()));
    // then: the end of the dial gives the place back
    dial.abort();
    let free = becomes(Duration::from_secs(2), || book.is_free_for_tests(b.me())).await;
    assert!(free, "the dropped dial kept the place");
}
