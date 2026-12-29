//! The direct phase hands the slow punch to the relay phase: at once for a random NAT, after `RELAY_DELAY` for
//! a NAT kind not yet known. The tests read what the filter of each phase answered, so they do not depend on the
//! path that a loopback dial takes.

use super::dial_stages::{Rehearsal, FILTER_SAID, LOCAL_NAT, MEMBER_ANSWERS};
use super::punch_book::PunchBook;
use super::*;
use crate::transport::net::contract::pid;
use crate::transport::net_hyper::test_cluster::{cluster_on, lan_address, Cluster};
use crate::transport::net_hyper::test_direct::{becomes, serving};
use crate::transport::net_hyper::test_relay::{candidate, fixed_source, relay_on};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::task::JoinHandle;
use tokio::time::Instant;
use townjump_dht_peeroxide::PeeroxideRelay;

const RANDOM: u64 = 3;
const UNKNOWN: u64 = 0;
const CONSISTENT: u64 = 2;

#[tokio::test]
async fn relay_phase_gets_the_place_of_a_slow_direct_phase() {
    // given, when
    let dial = Dial::silent(UNKNOWN).await;
    // then: the direct phase has the place
    assert!(becomes(RELAY_DELAY, || dial.count() == 1).await, "no punch");
    assert!(!dial.place_is_free(), "nothing holds the place");
    // then: the relay phase gets it at the delay
    assert!(
        becomes(RELAY_DELAY * 2, || dial.count() == 2).await,
        "no relay phase"
    );
    assert!(dial.started.elapsed() >= RELAY_DELAY);
    assert!(
        dial.started.elapsed() < DIRECT_LIMIT,
        "the handover came late"
    );
    assert_eq!(dial.said(), [true, true], "a phase was refused");
    assert!(!dial.place_is_free());
    dial.ends_and_frees_the_place().await;
}

#[tokio::test]
async fn random_nat_hands_the_punch_to_the_relay_phase_at_once() {
    // given, when
    let dial = Dial::silent(RANDOM).await;
    // then
    assert!(
        becomes(RELAY_DELAY, || dial.count() == 2).await,
        "no relay phase"
    );
    assert!(
        dial.started.elapsed() < RELAY_DELAY,
        "the dial waited for the delay"
    );
    assert_eq!(dial.said(), [false, true]);
    assert!(!dial.place_is_free(), "the relay phase does not punch");
    dial.ends_and_frees_the_place().await;
}

#[tokio::test]
async fn reachable_node_punches_a_random_member_until_the_delay() {
    // given: a node that others can reach, and a member with a random NAT
    let dial = Dial::start(RANDOM, CONSISTENT, false).await;
    // then: the direct phase punches, and the relay phase does not start
    assert!(becomes(RELAY_DELAY, || dial.count() == 1).await, "no punch");
    assert_eq!(dial.said(), [true]);
    assert!(
        becomes(RELAY_DELAY * 2, || dial.count() == 2).await,
        "no relay phase"
    );
    assert!(
        dial.started.elapsed() >= RELAY_DELAY,
        "the dial handed over before the delay"
    );
    assert_eq!(dial.said(), [true, true]);
    dial.ends_and_frees_the_place().await;
}

#[tokio::test]
async fn node_behind_a_nat_hands_over_a_random_member_at_once() {
    // given: a node that nobody can reach, and a member with a random NAT
    let dial = Dial::start(RANDOM, CONSISTENT, true).await;
    // then
    assert!(
        becomes(RELAY_DELAY, || dial.count() == 2).await,
        "no relay phase"
    );
    assert!(
        dial.started.elapsed() < RELAY_DELAY,
        "the dial waited for the delay"
    );
    assert_eq!(dial.said(), [false, true]);
    dial.ends_and_frees_the_place().await;
}

// --- setup and helpers ---

/// A dial of A to B with a relay of a member, where every punch finds no path.
struct Dial {
    to: PeerId,
    book: Arc<PunchBook>,
    said: Arc<Mutex<Vec<bool>>>,
    started: Instant,
    task: JoinHandle<NetResult<()>>,
    _nodes: (Arc<HyperTransport>, Arc<HyperTransport>),
    _relay: PeeroxideRelay,
    _cluster: Cluster,
}

impl Dial {
    /// The members answer with a NAT of kind `firewall` on both sides; nobody can reach the node.
    async fn silent(firewall: u64) -> Dial {
        Dial::start(firewall, firewall, true).await
    }

    /// The members answer with a NAT of kind `firewall`; the node has one of kind `local`. With `firewalled`
    /// nobody can reach the node from outside.
    async fn start(firewall: u64, local: u64, firewalled: bool) -> Dial {
        let cl = cluster_on(&lan_address(), 4).await;
        let (a, b) = (serving(&cl, 1).await, serving(&cl, 2).await);
        a.set_dial_faults_for_tests(DialFaults {
            firewalled: Some(firewalled),
            ..Default::default()
        });
        let relay = relay_on(&cl).await;
        a.set_relay_source(Some(fixed_source(vec![candidate(pid(10), &relay)])));
        let book = a.punch_book();
        let said = Arc::new(Mutex::new(Vec::new()));
        let rehearsal = Rehearsal {
            firewall,
            then_silent: true,
        };
        let started = Instant::now();
        let (dialer, to, log) = (a.clone(), b.me(), said.clone());
        let task = crate::transport::net::task_label::spawn(FILTER_SAID.scope(log, async move {
            let dial = dialer.dialer.dial_with_path(to);
            let dial = MEMBER_ANSWERS.scope(rehearsal, dial);
            LOCAL_NAT.scope(local, dial).await.map(drop)
        }));
        Dial {
            to,
            book,
            said,
            started,
            task,
            _nodes: (a, b),
            _relay: relay,
            _cluster: cl,
        }
    }

    fn said(&self) -> Vec<bool> {
        self.said.lock().unwrap().clone()
    }

    fn count(&self) -> usize {
        self.said().len()
    }

    fn place_is_free(&self) -> bool {
        self.book.is_free_for_tests(self.to)
    }

    async fn ends_and_frees_the_place(self) {
        self.task.abort();
        let free = becomes(Duration::from_secs(2), || self.place_is_free()).await;
        assert!(free, "the dropped dial kept the place");
    }
}
