//! Tests for `recent_addrs.rs`: which two addresses are kept.

use std::net::SocketAddr;

use super::*;
use crate::transport::net::{NodeSecret, RelayRef};

fn sock(text: &str) -> SocketAddr {
    text.parse().expect("address")
}

#[test]
fn first_address_stands_alone() {
    let fresh = sock("192.168.1.2:1");
    assert_eq!(recent_pair(fresh, &[]), vec![fresh]);
}

#[test]
fn other_kind_is_kept_before_a_newer_one_of_the_same_kind() {
    let fresh = sock("203.0.113.6:1");
    let newer_outside = sock("203.0.113.5:1");
    let home = sock("192.168.1.2:1");
    assert_eq!(
        recent_pair(fresh, &[newer_outside, home]),
        vec![fresh, home]
    );
}

#[test]
fn same_kind_is_kept_when_there_is_no_other() {
    let fresh = sock("203.0.113.7:1");
    let newer = sock("203.0.113.6:1");
    let older = sock("203.0.113.5:1");
    assert_eq!(recent_pair(fresh, &[newer, older]), vec![fresh, newer]);
}

#[test]
fn repeated_address_moves_to_the_front() {
    let fresh = sock("203.0.113.5:1");
    let other = sock("203.0.113.6:1");
    assert_eq!(recent_pair(fresh, &[other, fresh]), vec![fresh, other]);
    assert_eq!(recent_pair(fresh, &[fresh]), vec![fresh]);
}

#[test]
fn cgnat_and_private_are_one_kind() {
    let fresh = sock("100.64.0.1:1");
    let private = sock("10.0.0.1:1");
    let outside = sock("203.0.113.5:1");
    assert_eq!(
        recent_pair(fresh, &[private, outside]),
        vec![fresh, outside]
    );
}

#[test]
fn relay_then_ipv4_then_ipv6_are_noted() {
    let (v4, v6) = (sock("192.168.1.2:1"), sock("[2001:db8::1]:1"));
    let relay = AddrHint::Relay(RelayRef::Url("https://relay.example/".into()));
    let mut addr = PeerAddr {
        id: NodeSecret::from_bytes(&[1; 32]).peer_id(),
        hints: vec![relay.clone(), AddrHint::Ip(v6), AddrHint::Ip(v4)],
    };
    order_for_noting(&mut addr, &[v4, v6]);
    assert_eq!(addr.hints, vec![relay, AddrHint::Ip(v4), AddrHint::Ip(v6)]);
}
