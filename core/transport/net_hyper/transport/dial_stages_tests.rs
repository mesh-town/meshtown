//! `Stage`: what the filter records, and how a real dial names its phases.

use super::*;
use crate::transport::net::addr::PeerAddr;
use crate::transport::net::contract::pid;
use crate::transport::net::transport::Transport;
use crate::transport::net_hyper::test_cluster::cluster;
use crate::transport::net_hyper::test_direct::{connect_within, serving};
use crate::transport::net_hyper::test_relay::{candidate, fixed_source, relay_on};
use crate::transport::net_hyper::transport::relay::DialFaults;
use std::time::Duration;
use tokio::time::advance;
use townjump_dht::HolepunchInfo;

const LIMIT: Duration = Duration::from_secs(20);
const NO_ANSWER: &str = "(no answer from the member)";
const ANSWERED: &str = "(the member answered in ";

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
    let alone = MEMBER_ANSWERS.scope((), failed_dial(false)).await;
    assert!(alone.contains(ANSWERED), "{alone}");
    let text = MEMBER_ANSWERS.scope((), failed_dial(true)).await;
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
    let dialed = MEMBER_ANSWERS.scope((), node.dialer.dial_with_path(pid(7)));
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
