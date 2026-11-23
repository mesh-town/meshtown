//! The choice of a table row (`pick.rs`).

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

use super::*;

fn src() -> SocketAddr {
    SocketAddr::new(IpAddr::V4(Ipv4Addr::new(10, 0, 0, 2)), 5000)
}

fn row(addr: IpAddr, port: u16, pid: u32) -> Row {
    Row { addr, port, pid }
}

#[test]
fn time_wait_row_is_skipped() {
    let ip = src().ip();
    let rows = [row(ip, 5000, 0), row(ip, 5000, 77)];
    assert_eq!(pick_owner(src(), &rows), Some(77));
}

#[test]
fn dual_stack_socket_owns_ipv4_flow() {
    let rows = [row(IpAddr::V6(Ipv6Addr::UNSPECIFIED), 5000, 42)];
    assert_eq!(pick_owner(src(), &rows), Some(42));
    let mapped = [row(
        IpAddr::V6(Ipv4Addr::new(10, 0, 0, 2).to_ipv6_mapped()),
        5000,
        43,
    )];
    assert_eq!(pick_owner(src(), &mapped), Some(43));
}

#[test]
fn exact_address_beats_wildcard() {
    let rows = [
        row(IpAddr::V4(Ipv4Addr::UNSPECIFIED), 5000, 1),
        row(src().ip(), 5000, 2),
    ];
    assert_eq!(pick_owner(src(), &rows), Some(2));
}

#[test]
fn another_port_or_family_does_not_match() {
    let v6 = SocketAddr::new(IpAddr::V6(Ipv6Addr::LOCALHOST), 5000);
    let rows = [
        row(IpAddr::V4(Ipv4Addr::UNSPECIFIED), 5000, 1),
        row(src().ip(), 5001, 2),
    ];
    assert_eq!(pick_owner(src(), &rows), Some(1));
    assert_eq!(pick_owner(v6, &rows), None);
}

#[test]
fn ipv4_wildcard_beats_dual_stack_wildcard() {
    let v4 = || row(IpAddr::V4(Ipv4Addr::UNSPECIFIED), 5000, 1);
    let v6 = || row(IpAddr::V6(Ipv6Addr::UNSPECIFIED), 5000, 2);
    assert_eq!(pick_owner(src(), &[v4(), v6()]), Some(1));
    assert_eq!(pick_owner(src(), &[v6(), v4()]), Some(1));
}

#[test]
fn other_address_on_the_port_does_not_match() {
    let rows = [row(IpAddr::V4(Ipv4Addr::new(10, 0, 0, 3)), 5000, 9)];
    assert_eq!(pick_owner(src(), &rows), None);
}
