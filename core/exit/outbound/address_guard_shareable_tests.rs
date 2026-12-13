//! Tests of the address check for shared devices (`is_shareable`, `is_private_v4`): each range of the table
//! with its neighbours outside, wrapped IPv4, and the own-address step.

use super::*;

fn ip(text: &str) -> IpAddr {
    text.parse::<IpAddr>().expect(text)
}

/// `is_shareable` with a probe that never finds an own address: only the static table decides.
fn open(text: &str) -> bool {
    shareable_unless_own(ip(text), |_| false)
}

#[test]
fn is_shareable_table() {
    let shareable = [
        "10.0.0.0",
        "10.255.255.255",
        "172.16.0.0",
        "172.31.255.255",
        "192.168.0.0",
        "192.168.255.255",
        "100.64.0.0",
        "100.127.255.255",
        "100.100.99.255",
        "100.100.101.0",
        "::ffff:10.0.0.1",
        "::192.168.1.1",
    ];
    for text in shareable {
        assert!(open(text), "{text} must be open");
    }
    let closed = [
        "9.255.255.255",
        "11.0.0.0",
        "172.15.255.255",
        "172.32.0.0",
        "192.167.255.255",
        "192.169.0.0",
        "100.63.255.255",
        "100.128.0.0",
        // services of Tailscale on the same computer
        "100.100.100.0",
        "100.100.100.100",
        "100.100.100.255",
        "::ffff:100.100.100.100",
        "127.0.0.1",
        "::ffff:127.0.0.1",
        "0.0.0.0",
        "169.254.1.1",
        "198.18.0.1",
        "198.19.255.255",
        "224.0.0.1",
        "255.255.255.255",
        "8.8.8.8",
        "::ffff:8.8.8.8",
        // IPv6 and NAT64 with a private IPv4 inside stay closed
        "::1",
        "fd00::1",
        "fe80::1",
        "2001:4860:4860::8888",
        "64:ff9b::a00:1",
    ];
    for text in closed {
        assert!(!open(text), "{text} must be closed");
    }
}

#[test]
fn private_v4_matches_the_open_ranges_only() {
    assert!(is_private_v4(Ipv4Addr::new(192, 168, 1, 50)));
    assert!(!is_private_v4(Ipv4Addr::new(100, 100, 100, 100)));
    assert!(!is_private_v4(Ipv4Addr::new(127, 0, 0, 1)));
}

#[test]
fn own_address_closes_a_private_address() {
    // given: a probe that knows 10.0.0.1 as own
    let own = |a: IpAddr| a == ip("10.0.0.1");
    // then: that address is closed and its neighbour is open
    assert!(!shareable_unless_own(ip("10.0.0.1"), own));
    assert!(shareable_unless_own(ip("10.0.0.2"), own));
}

#[test]
fn wrapped_own_address_reaches_the_probe_as_ipv4() {
    // given: a probe that records what it is asked and finds no own address
    let asked = std::cell::RefCell::new(Vec::new());
    let probe = |a: IpAddr| {
        asked.borrow_mut().push(a);
        false
    };
    // when: the mapped and the compatible forms of a private address are checked
    let open = ["::ffff:10.0.0.1", "::10.0.0.1"].map(|a| shareable_unless_own(ip(a), probe));
    // then: both are open and the probe saw the plain IPv4 form
    assert_eq!(open, [true, true]);
    assert_eq!(*asked.borrow(), [ip("10.0.0.1"), ip("10.0.0.1")]);
    // and: an own address is closed in both forms
    let own = |a: IpAddr| a == ip("10.0.0.1");
    assert!(!shareable_unless_own(ip("::ffff:10.0.0.1"), own));
    assert!(!shareable_unless_own(ip("::10.0.0.1"), own));
}

#[test]
fn a_real_own_private_address_is_not_shareable() {
    let Some(IpAddr::V4(src)) = outgoing_source() else {
        eprintln!("no default IPv4 route — own address probe skipped");
        return;
    };
    if !is_private_v4(src) {
        eprintln!("the outgoing address is not private — own address probe skipped");
        return;
    }
    assert!(!is_shareable(IpAddr::V4(src)));
    assert!(!is_shareable(ip(&format!("::ffff:{src}"))));
}

fn outgoing_source() -> Option<IpAddr> {
    let sock = UdpSocket::bind("0.0.0.0:0").ok()?;
    sock.connect("192.0.2.1:9").ok()?;
    sock.local_addr().ok().map(|addr| addr.ip())
}
