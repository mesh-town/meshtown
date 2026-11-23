//! Network fingerprint and transitions: pure functions, no OS.

use super::*;
use std::net::{Ipv4Addr, Ipv6Addr};

fn v4(a: u8, b: u8, c: u8, d: u8) -> IpAddr {
    IpAddr::V4(Ipv4Addr::new(a, b, c, d))
}

fn fp(addrs: Vec<IpAddr>, route: Option<&str>, woke: Option<Instant>) -> Option<Fingerprint> {
    fingerprint(addrs, route, woke)
}

#[test]
fn fingerprint_is_none_with_only_loopback_and_link_local() {
    let addrs = vec![v4(127, 0, 0, 1), v4(169, 254, 3, 4)];
    assert_eq!(fp(addrs, Some("en0"), None), None);
}

#[test]
fn fingerprint_is_none_without_default_route() {
    assert_eq!(fp(vec![v4(192, 168, 1, 5)], None, None), None);
}

#[test]
fn fingerprint_ignores_address_order() {
    let a = fp(vec![v4(10, 0, 0, 1), v4(192, 168, 1, 5)], Some("en0"), None);
    let b = fp(vec![v4(192, 168, 1, 5), v4(10, 0, 0, 1)], Some("en0"), None);
    assert!(a.is_some());
    assert_eq!(a, b);
}

#[test]
fn fingerprint_differs_on_new_address() {
    let a = fp(vec![v4(192, 168, 1, 5)], Some("en0"), None);
    let b = fp(vec![v4(192, 168, 1, 6)], Some("en0"), None);
    assert_ne!(a, b);
}

#[test]
fn fingerprint_differs_after_wake() {
    let a = fp(vec![v4(192, 168, 1, 5)], Some("en0"), None);
    let b = fp(vec![v4(192, 168, 1, 5)], Some("en0"), Some(Instant::now()));
    assert_ne!(a, b);
}

#[test]
fn fingerprint_ignores_ipv6() {
    let v6 = IpAddr::V6(Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 1));
    let a = fp(vec![v4(192, 168, 1, 5)], Some("en0"), None);
    let b = fp(vec![v4(192, 168, 1, 5), v6], Some("en0"), None);
    assert!(a.is_some());
    assert_eq!(a, b);
}

#[test]
fn step_maps_transitions() {
    let a = fp(vec![v4(10, 0, 0, 1)], Some("en0"), None);
    let b = fp(vec![v4(10, 0, 0, 2)], Some("en0"), None);
    let row = [a.clone(), a, b.clone(), None, None, b];
    let got: Vec<NetEvent> = row
        .windows(2)
        .filter_map(|w| net_event_between(&w[0], &w[1]))
        .collect();
    assert_eq!(
        got,
        vec![NetEvent::Changed, NetEvent::Lost, NetEvent::Changed]
    );
}

#[test]
fn step_from_none_to_none_is_silent() {
    assert_eq!(net_event_between(&None, &None), None);
}

fn eth(addr: IpAddr) -> Seen {
    ("Ethernet".into(), vec![addr])
}

fn event_after(prev: &Option<Fingerprint>, seen: &[Seen], route: &str) -> Option<NetEvent> {
    let next = fingerprint_without_own(seen, Some(route), None, prev.as_ref());
    net_event_between(prev, &next)
}

fn before() -> Option<Fingerprint> {
    fp(vec![v4(192, 168, 1, 5)], Some("Ethernet"), None)
}

#[test]
fn own_tunnel_adapter_is_not_a_change() {
    let seen = [
        eth(v4(192, 168, 1, 5)),
        ("wintun".into(), vec![v4(10, 0, 0, 2)]),
    ];
    assert_eq!(event_after(&before(), &seen, "wintun"), None);
}

#[test]
fn physical_change_under_tunnel_is_a_change() {
    let seen = [
        eth(v4(192, 168, 1, 6)),
        ("wintun".into(), vec![v4(10, 0, 0, 2)]),
    ];
    assert_eq!(
        event_after(&before(), &seen, "wintun"),
        Some(NetEvent::Changed)
    );
}

#[test]
fn other_vpn_route_is_a_change() {
    for other in ["utun9", "wg0"] {
        let seen = [
            eth(v4(192, 168, 1, 5)),
            (other.into(), vec![v4(10, 8, 0, 2)]),
        ];
        assert_eq!(
            event_after(&before(), &seen, other),
            Some(NetEvent::Changed),
            "{other}"
        );
    }
}

const GUID: &str = "{00000000-0000-0000-AB08-CADB462E0DFA}";

fn on_windows(physical: IpAddr, other: Seen) -> Option<NetEvent> {
    let prev = fp(vec![v4(192, 168, 1, 5)], Some("0.0.0.0"), None);
    event_after(&prev, &[eth(physical), other], "0.0.0.0")
}

#[test]
fn own_tunnel_on_windows_is_not_a_change() {
    let own = (GUID.into(), vec![v4(10, 0, 0, 33)]);
    assert_eq!(on_windows(v4(192, 168, 1, 5), own), None);
}

#[test]
fn other_vpn_on_windows_is_a_change() {
    let other = (
        "{11111111-0000-0000-AB08-CADB462E0DFA}".into(),
        vec![v4(10, 8, 0, 2)],
    );
    assert_eq!(
        on_windows(v4(192, 168, 1, 5), other),
        Some(NetEvent::Changed)
    );
}

#[test]
fn tunnel_address_on_the_only_lan_is_a_network() {
    let seen = [("Wi-Fi".to_string(), vec![v4(10, 0, 0, 33)])];
    assert!(fingerprint_without_own(&seen, Some("Wi-Fi"), None, None).is_some());
}

#[test]
fn moving_to_a_lan_with_tunnel_address_is_not_lost() {
    let seen = [eth(v4(10, 0, 0, 33))];
    assert_eq!(
        event_after(&before(), &seen, "Ethernet"),
        Some(NetEvent::Changed)
    );
}

#[test]
fn moving_to_a_lan_with_tunnel_address_on_windows_is_not_lost() {
    let prev = fp(vec![v4(192, 168, 1, 5)], Some("0.0.0.0"), None);
    let seen = [(GUID.to_string(), vec![v4(10, 0, 0, 33)])];
    assert_eq!(
        event_after(&prev, &seen, "0.0.0.0"),
        Some(NetEvent::Changed)
    );
}

#[test]
fn route_to_other_physical_is_a_change() {
    let prev = fp(
        vec![v4(192, 168, 1, 5), v4(192, 168, 1, 7)],
        Some("Ethernet"),
        None,
    );
    let seen = [
        eth(v4(192, 168, 1, 5)),
        ("Wi-Fi".into(), vec![v4(192, 168, 1, 7)]),
    ];
    assert_eq!(event_after(&prev, &seen, "Wi-Fi"), Some(NetEvent::Changed));
}
