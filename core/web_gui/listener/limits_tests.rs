//! Tests for `limits.rs`: the shares of the places.

use std::net::Ipv4Addr;

use super::*;

const LOOPBACK: IpAddr = IpAddr::V4(Ipv4Addr::LOCALHOST);

fn home(last: u8) -> IpAddr {
    IpAddr::V4(Ipv4Addr::new(192, 168, 1, last))
}

fn fill(places: &Places, client: IpAddr, count: usize) -> Vec<Place> {
    (0..count)
        .map(|_| places.take(client).expect("a free place"))
        .collect()
}

/// 64 places taken by four home addresses.
fn fill_network(places: &Places) -> Vec<Place> {
    (1..=4).flat_map(|n| fill(places, home(n), 16)).collect()
}

#[test]
fn local_network_leaves_the_loopback_share() {
    let places = Places::default();
    let network = fill_network(&places);
    assert!(places.take(home(5)).is_none(), "the network share has 64");
    let local = fill(&places, LOOPBACK, 64);
    assert!(places.take(LOOPBACK).is_none(), "the loopback share has 64");
    drop((network, local));

    let places = Places::default();
    let local = fill(&places, LOOPBACK, 64);
    let network = fill_network(&places);
    assert_eq!((local.len(), network.len()), (64, 64));
}

#[test]
fn one_address_gets_sixteen_places() {
    let places = Places::default();
    let mut held = fill(&places, home(1), 16);
    assert!(places.take(home(1)).is_none());
    assert!(places.take(home(2)).is_some());
    held.pop();
    held.push(places.take(home(1)).expect("the returned place"));
    assert!(
        places.take(home(1)).is_none(),
        "one returned place gives one place"
    );
}

#[test]
fn a_refusal_takes_nothing() {
    let places = Places::default();
    let mut network = fill_network(&places);
    let mut local = fill(&places, LOOPBACK, 64);
    for _ in 0..100 {
        assert!(places.take(home(1)).is_none());
        assert!(places.take(home(5)).is_none());
        assert!(places.take(LOOPBACK).is_none());
    }
    network.remove(0);
    local.pop();
    assert!(places.take(home(1)).is_some());
    assert!(places.take(LOOPBACK).is_some());
}

#[test]
fn an_address_without_places_leaves_no_entry() {
    let places = Places::default();
    let held = fill(&places, home(1), 2);
    assert_eq!(places.counts().by_address.get(&home(1)), Some(&2));
    drop(held);
    assert!(places.counts().by_address.is_empty());
}
