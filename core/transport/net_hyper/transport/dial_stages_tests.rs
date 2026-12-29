//! `Stage`: what the filter records, and how a real dial names its phases.

use super::*;
use crate::transport::net::addr::PeerAddr;
use crate::transport::net::contract::pid;
use crate::transport::net::transport::Transport;
use crate::transport::net_hyper::test_cluster::cluster;
use crate::transport::net_hyper::test_direct::{connect_within, serving};
use crate::transport::net_hyper::test_relay::{candidate, fixed_source, relay_on};
use crate::transport::net_hyper::transport::punch_book::{PunchBook, Ticket};
use crate::transport::net_hyper::transport::relay::DialFaults;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Duration;
use tokio::time::advance;
use townjump_dht::HolepunchInfo;

const LIMIT: Duration = Duration::from_secs(20);
const NO_ANSWER: &str = "(no answer from the member)";
const ANSWERED: &str = "(the member answered in ";
/// The member answers with a NAT kind not yet known, and the dial then goes on.
const AT_ONCE: Rehearsal = Rehearsal {
    firewall: 0,
    then_silent: false,
};

fn seen() -> HolepunchInfo {
    HolepunchInfo {
        remote_firewall: 2,
        local_firewall: 3,
        remote_addresses: Vec::new(),
        local_addresses: Vec::new(),
    }
}

#[test]
fn silent_member_is_no_answer() {
    let stage = Stage::default();
    let _filter = stage.filter();
    assert_eq!(stage.outcome(), "no answer from the member");
}

#[tokio::test(start_paused = true)]
async fn answer_time_is_kept() {
    let stage = Stage::default();
    let filter = stage.filter();
    advance(Duration::from_millis(1234)).await;
    filter(&seen());
    assert_eq!(stage.outcome(), "the member answered in 1234 ms, no path");
}

#[tokio::test(start_paused = true)]
async fn second_call_keeps_the_first_time() {
    let stage = Stage::default();
    let filter = stage.filter();
    advance(Duration::from_millis(40)).await;
    filter(&seen());
    advance(Duration::from_millis(500)).await;
    filter(&seen());
    assert_eq!(stage.outcome(), "the member answered in 40 ms, no path");
}

#[test]
fn filter_always_allows() {
    let filter = Stage::default().filter();
    assert!(filter(&seen()));
    assert!(filter(&seen()));
}

/// The text of the error of a dial to a member that does not exist.
async fn failed_dial(relayed: bool) -> String {
    let cl = cluster(3).await;
    let node = serving(&cl, 2).await;
    if relayed {
        let relay = relay_on(&cl).await;
        node.set_relay_source(Some(fixed_source(vec![candidate(pid(9), &relay)])));
    }
    let dialed = tokio::time::timeout(LIMIT, node.dialer.dial_with_path(pid(7))).await;
    match dialed.expect("dial deadline") {
        Ok(_) => panic!("an unknown member cannot be reached"),
        Err(e) => e.to_string(),
    }
}

#[tokio::test]
async fn unknown_member_reports_no_answer() {
    let text = failed_dial(false).await;
    assert!(text.ends_with(NO_ANSWER), "{text}");
}

#[tokio::test]
async fn unknown_member_names_both_phases_of_a_dial_with_a_relay() {
    let text = failed_dial(true).await;
    let (direct, relay) = text.split_once("; through a relay: ").expect("two phases");
    assert!(direct.ends_with(NO_ANSWER), "{text}");
    assert!(relay.ends_with(NO_ANSWER), "{text}");
}

#[tokio::test]
async fn each_phase_hands_its_own_stage_to_its_dial() {
    let alone = MEMBER_ANSWERS.scope(AT_ONCE, failed_dial(false)).await;
    assert!(alone.contains(ANSWERED), "{alone}");
    let text = MEMBER_ANSWERS.scope(AT_ONCE, failed_dial(true)).await;
    let (direct, relay) = text.split_once("; through a relay: ").expect("two phases");
    assert!(direct.contains(ANSWERED), "{text}");
    assert!(relay.contains(ANSWERED), "{text}");
}

#[tokio::test]
async fn vetoed_dial_through_a_relay_keeps_its_veto() {
    // given: the test lever of the transport refuses the punch of the relay dial
    let cl = cluster(3).await;
    let node = serving(&cl, 2).await;
    let relay = relay_on(&cl).await;
    node.set_relay_source(Some(fixed_source(vec![candidate(pid(9), &relay)])));
    node.set_dial_faults_for_tests(DialFaults {
        direct_fails: true,
        ..Default::default()
    });
    // when
    let dialed = MEMBER_ANSWERS.scope(AT_ONCE, node.dialer.dial_with_path(pid(7)));
    let dialed = tokio::time::timeout(LIMIT, dialed).await;
    // then: the veto stays in place of the filter of the stage
    let text = dialed
        .expect("dial deadline")
        .err()
        .expect("no member")
        .to_string();
    let (_, relayed) = text.split_once("; through a relay: ").expect("two phases");
    assert!(relayed.ends_with(NO_ANSWER), "{text}");
}

#[tokio::test]
async fn successful_dial_goes_the_same_way_with_the_filter() {
    // given
    let cl = cluster(3).await;
    let (server, node) = (serving(&cl, 1).await, serving(&cl, 2).await);
    let to = PeerAddr::new(server.me());
    connect_within(&node, &to, LIMIT).await.expect("warm up");
    let dial = |filter| {
        let opts = townjump_dht::ConnectOpts {
            holepunch: filter,
            ..Default::default()
        };
        townjump_dht::Dht::connect(&*node.dialer.node, *server.me().as_bytes(), opts)
    };
    // when
    let plain = tokio::time::timeout(LIMIT, dial(None)).await;
    let named = tokio::time::timeout(LIMIT, dial(Some(Stage::default().filter()))).await;
    // then
    let plain = plain.expect("deadline").expect("plain dial");
    let named = named.expect("deadline").expect("dial with the filter");
    assert_eq!(plain.is_relayed(), named.is_relayed());
    assert_eq!(plain.remote_public_key, named.remote_public_key);
}

#[test]
fn only_two_lasting_nat_kinds_make_a_fast_punch() {
    // (remote, local, slow)
    let table = [
        (0, 0, true),
        (0, 1, true),
        (0, 2, true),
        (0, 3, true),
        (1, 0, true),
        (1, 1, false),
        (1, 2, false),
        (1, 3, true),
        (2, 0, true),
        (2, 1, false),
        (2, 2, false),
        (2, 3, true),
        (3, 0, true),
        (3, 1, true),
        (3, 2, true),
        (3, 3, true),
    ];
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .expect("runtime");
    let _inside = runtime.enter();
    for (remote_firewall, local_firewall, slow) in table {
        let stage = Stage::default();
        stage.filter()(&HolepunchInfo {
            remote_firewall,
            local_firewall,
            ..seen()
        });
        assert_eq!(
            stage.slow_punch(),
            slow,
            "{remote_firewall}/{local_firewall}"
        );
    }
}

#[test]
fn silent_member_is_not_a_slow_punch() {
    assert!(!Stage::default().slow_punch());
}

/// How long a dial to a silent punch takes, on a paused clock that starts after the setup.
async fn silent_dial_time(relayed: bool, firewall: u64) -> Duration {
    let cl = cluster(3).await;
    let node = serving(&cl, 2).await;
    if relayed {
        let relay = relay_on(&cl).await;
        node.set_relay_source(Some(fixed_source(vec![candidate(pid(9), &relay)])));
    }
    tokio::time::pause();
    let rehearsal = Rehearsal {
        firewall,
        then_silent: true,
    };
    let started = tokio::time::Instant::now();
    let dialed = MEMBER_ANSWERS.scope(rehearsal, node.dialer.dial_with_path(pid(7)));
    assert!(dialed.await.is_err(), "a silent punch gives no path");
    started.elapsed()
}

fn assert_about(took: Duration, secs: u64) {
    let want = Duration::from_secs(secs);
    let slack = Duration::from_millis(100);
    assert!(took >= want && took < want + slack, "took {took:?}");
}

#[tokio::test]
async fn dial_without_a_relay_waits_for_a_slow_punch() {
    assert_about(silent_dial_time(false, 3).await, 20);
}

#[tokio::test]
async fn dial_without_a_relay_keeps_its_limit_for_lasting_nats() {
    assert_about(silent_dial_time(false, 2).await, 10);
}

#[tokio::test]
async fn relay_phase_that_takes_over_a_slow_punch_waits_for_it() {
    assert_about(silent_dial_time(true, 3).await, 20);
}

#[tokio::test]
async fn relay_phase_keeps_its_limit_for_lasting_nats() {
    assert_about(silent_dial_time(true, 2).await, 5 + 8);
}

/// The answer of a member with these two NAT kinds.
fn nats(remote_firewall: u64, local_firewall: u64) -> HolepunchInfo {
    HolepunchInfo {
        remote_firewall,
        local_firewall,
        ..seen()
    }
}

/// A book, and a stage of a dial to one of its peers that has a relay.
fn relayed_stage() -> (Arc<PunchBook>, Stage) {
    let book = Arc::<PunchBook>::default();
    let stage = Stage::relayed(book.clone(), pid(7));
    (book, stage)
}

fn take_place(book: &Arc<PunchBook>) -> Option<Ticket> {
    book.ask(pid(7), false, false, tokio::time::Instant::now())
}

#[test]
fn a_dial_without_a_relay_always_punches() {
    let filter = Stage::default().filter();
    assert!(filter(&nats(3, 3)));
}

#[test]
fn two_lasting_nats_take_no_place() {
    let (book, stage) = relayed_stage();
    let filter = stage.filter();
    assert!(filter(&nats(2, 1)));
    assert!(book.is_free_for_tests(pid(7)));
    let _held = take_place(&book);
    assert!(filter(&nats(2, 2)));
}

#[test]
fn the_same_dial_asks_twice_and_keeps_its_ticket() {
    let (book, stage) = relayed_stage();
    let idle = Arc::new(AtomicBool::new(false));
    let seen_idle = idle.clone();
    let filter = stage.filter_when(move || seen_idle.load(Relaxed));
    assert!(filter(&nats(3, 2)));
    // An idle node gets no new ticket, so only the kept one lets this call pass.
    idle.store(true, Relaxed);
    assert!(filter(&nats(3, 2)));
    assert!(!book.is_free_for_tests(pid(7)));
    drop(filter);
    assert!(book.is_free_for_tests(pid(7)), "the filter kept the place");
}

#[test]
fn a_refused_punch_is_not_slow() {
    let (book, stage) = relayed_stage();
    let _held = take_place(&book);
    let filter = stage.filter();
    assert!(!filter(&nats(3, 2)));
    assert!(stage.answered());
    assert!(!stage.slow_punch());
}

#[test]
fn a_punch_that_is_allowed_on_the_second_call_is_slow() {
    let (book, stage) = relayed_stage();
    let held = take_place(&book);
    let filter = stage.filter();
    assert!(!filter(&nats(3, 2)));
    drop(held);
    assert!(filter(&nats(3, 2)));
    assert!(stage.slow_punch());
}

#[test]
fn an_idle_node_punches_only_a_nat_that_is_not_known_to_be_random() {
    // (remote, local, allowed)
    for (remote, local, allowed) in [(3, 2, false), (2, 3, false), (0, 2, true), (2, 0, true)] {
        let (_book, stage) = relayed_stage();
        let filter = stage.filter_when(|| true);
        assert_eq!(filter(&nats(remote, local)), allowed, "{remote}/{local}");
    }
}

#[tokio::test]
async fn the_filter_reads_the_idle_switch_of_the_process() {
    let (_book, stage) = relayed_stage();
    let filter = stage.filter();
    crate::transport::net::idle::process().set(true);
    let allowed = filter(&nats(3, 2));
    crate::transport::net::idle::process().set(false);
    assert!(!allowed);
}

#[test]
fn after_the_handover_a_slow_punch_is_refused_without_the_book() {
    // given: the place is free
    let (book, stage) = direct_stage();
    let filter = stage.filter();
    stage.leave_slow_punch();
    // when, then
    assert!(!filter(&nats(0, 2)));
    assert!(book.is_free_for_tests(pid(7)), "the book was asked");
    let (_book, before) = relayed_stage();
    assert!(before.filter()(&nats(0, 2)), "no handover, yet refused");
}

#[test]
fn after_the_handover_a_lasting_pair_punches() {
    let (_book, stage) = direct_stage();
    let filter = stage.filter();
    stage.leave_slow_punch();
    assert!(filter(&nats(2, 1)));
    assert!(!stage.slow_punch());
}

/// A book, and the stage of the direct phase of a dial to one of its peers.
fn direct_stage() -> (Arc<PunchBook>, Stage) {
    let book = Arc::<PunchBook>::default();
    let stage = Stage::relayed_direct(book.clone(), pid(7), false);
    (book, stage)
}

/// What one call of a filter did: the answer, whether the place is free after it, and whether the sign is given.
fn call(book: &Arc<PunchBook>, stage: &Stage, pair: (u64, u64), late: bool) -> (bool, bool, bool) {
    let filter = stage.filter();
    if late {
        stage.leave_slow_punch();
    }
    let allowed = filter(&nats(pair.0, pair.1));
    (
        allowed,
        book.is_free_for_tests(pid(7)),
        stage.is_handed_over(),
    )
}

fn every_pair() -> impl Iterator<Item = (u64, u64)> {
    (0..4).flat_map(|remote| (0..4).map(move |local| (remote, local)))
}

fn lasting(pair: (u64, u64)) -> bool {
    matches!(pair.0, 1 | 2) && matches!(pair.1, 1 | 2)
}

#[tokio::test]
async fn the_direct_phase_punches_no_nat_that_is_known_to_be_random() {
    for pair in every_pair() {
        for late in [false, true] {
            let (book, stage) = direct_stage();
            let got = call(&book, &stage, pair, late);
            let random = pair.0 == 3 || pair.1 == 3;
            // (allowed, place free, sign given)
            let want = match (lasting(pair), random || late) {
                (true, _) => (true, true, false),
                (false, true) => (false, true, true),
                (false, false) => (true, false, false),
            };
            assert_eq!(got, want, "{pair:?} late {late}");
        }
    }
}

#[tokio::test]
async fn a_reachable_node_asks_the_book_for_a_random_member() {
    for pair in every_pair() {
        for late in [false, true] {
            let book = Arc::<PunchBook>::default();
            let stage = Stage::relayed_direct(book.clone(), pid(7), true);
            let got = call(&book, &stage, pair, late);
            // (allowed, place free, sign given); the second kind of the pair is the one of this node
            let want = match (lasting(pair), pair.1 == 3 || late) {
                (true, _) => (true, true, false),
                (false, true) => (false, true, true),
                (false, false) => (true, false, false),
            };
            assert_eq!(got, want, "{pair:?} late {late}");
        }
    }
}

#[tokio::test]
async fn the_relay_phase_punches_every_pair_and_gives_no_sign() {
    for pair in every_pair() {
        let (book, stage) = relayed_stage();
        let got = call(&book, &stage, pair, false);
        assert_eq!(got, (true, lasting(pair), false), "{pair:?}");
    }
}

#[tokio::test]
async fn a_refusal_of_the_book_gives_the_sign_in_the_direct_phase() {
    let (book, stage) = direct_stage();
    let _held = take_place(&book);
    assert!(!stage.filter()(&nats(0, 2)));
    assert!(stage.is_handed_over());
    let (book, stage) = relayed_stage();
    let _held = take_place(&book);
    assert!(!stage.filter()(&nats(0, 2)));
    assert!(!stage.is_handed_over(), "only the direct phase hands over");
}

#[tokio::test]
async fn a_refusal_of_the_direct_phase_gives_its_place_back() {
    // given: the direct phase holds the place for a NAT kind not yet known
    let (book, stage) = direct_stage();
    let filter = stage.filter();
    assert!(filter(&nats(0, 2)));
    // when: the next call knows that the NAT is random
    assert!(!filter(&nats(3, 2)));
    // then
    assert!(book.is_free_for_tests(pid(7)), "the place is still taken");
    assert!(stage.is_handed_over());
    assert!(!stage.slow_punch());
}
