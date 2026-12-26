//! The physical interface of a phone: pure functions, no OS.

use super::*;
use crate::iface_bind::OWN_TUNNEL_V4;
use std::net::{IpAddr, Ipv4Addr};

fn ifc(name: &str, addr: [u8; 4]) -> Seen {
    (name.to_string(), vec![IpAddr::V4(Ipv4Addr::from(addr))])
}

fn wifi() -> Seen {
    ifc("en0", [192, 168, 1, 5])
}

fn cellular() -> Seen {
    ifc("pdp_ip0", [100, 64, 0, 7])
}

#[test]
fn wifi_wins_over_cellular() {
    let seen = [cellular(), ifc("en2", [172, 20, 10, 1]), wifi()];
    assert_eq!(physical_route(&seen), Some("en0"));
}

#[test]
fn cellular_without_wifi() {
    assert_eq!(physical_route(&[cellular()]), Some("pdp_ip0"));
}

#[test]
fn wifi_without_ipv4_gives_cellular() {
    let v6 = ("en0".to_string(), vec!["2001:db8::1".parse().unwrap()]);
    assert_eq!(physical_route(&[v6, cellular()]), Some("pdp_ip0"));
}

#[test]
fn link_local_wifi_is_not_a_network() {
    let seen = [ifc("en0", [169, 254, 3, 4]), cellular()];
    assert_eq!(physical_route(&seen), Some("pdp_ip0"));
}

#[test]
fn own_tunnel_is_never_the_route() {
    let utun = ifc("utun4", [10, 0, 0, 2]);
    let other = ("utun5".to_string(), vec![IpAddr::V4(OWN_TUNNEL_V4)]);
    assert_eq!(physical_route(&[utun.clone(), other.clone()]), None);
    assert_eq!(physical_route(&[utun, other, cellular()]), Some("pdp_ip0"));
}

#[test]
fn nothing_usable_gives_none() {
    let seen = [
        ifc("lo0", [127, 0, 0, 1]),
        ifc("utun4", [10, 0, 0, 2]),
        ifc("bridge100", [192, 168, 64, 1]),
        ifc("en0", [169, 254, 3, 4]),
    ];
    assert_eq!(physical_route(&seen), None);
}

#[test]
fn other_en_by_lowest_number() {
    let seen = [
        cellular(),
        ifc("en10", [192, 168, 3, 5]),
        ifc("en2", [192, 168, 2, 5]),
    ];
    assert_eq!(physical_route(&seen), Some("en2"));
}

#[test]
fn wifi_with_the_desktop_tunnel_address_is_the_route() {
    let wifi = ("en0".to_string(), vec![IpAddr::V4(OWN_TUNNEL_V4)]);
    let utun = ifc("utun4", [10, 0, 0, 2]);
    assert_eq!(physical_route(&[wifi, utun, cellular()]), Some("en0"));
}
