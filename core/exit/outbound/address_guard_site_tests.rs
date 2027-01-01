//! Tests of the address check for shared sites (`site_address_unless_own`): public addresses are open,
//! everything else the exit closes stays closed, the own address is closed, a wrapped IPv4 is judged as IPv4.

use super::*;

fn ip(text: &str) -> IpAddr {
    text.parse::<IpAddr>().expect(text)
}

/// The check with a probe that never finds an own address: only the static tables decide.
fn open(text: &str) -> bool {
    site_address_unless_own(ip(text), |_| false)
}

#[test]
fn site_address_table() {
    let open_now = [
        "10.1.2.3",
        "172.16.0.9",
        "192.168.1.50",
        "100.64.0.1",
        "100.100.101.1",
        "8.8.8.8",
        "93.184.216.34",
        "::ffff:10.0.0.1",
        "::ffff:8.8.8.8",
        "2606:4700:4700::1111",
    ];
    for text in open_now {
        assert!(open(text), "{text} must be open");
    }
    let closed = [
        "127.0.0.1",
        "0.0.0.0",
        "169.254.1.1",
        "198.18.0.5",
        "224.0.0.1",
        "255.255.255.255",
        "100.100.100.100",
        "::ffff:127.0.0.1",
        "::1",
        "fd00::1",
        "fe80::1",
        "64:ff9b::a00:1",
        "2002:c000:204::1",
    ];
    for text in closed {
        assert!(!open(text), "{text} must be closed");
    }
}

#[test]
fn public_address_is_open_for_a_site_and_closed_for_a_device() {
    assert!(site_address_unless_own(ip("8.8.8.8"), |_| false));
    assert!(!shareable_unless_own(ip("8.8.8.8"), |_| false));
}

#[test]
fn own_address_is_closed_for_a_site() {
    let own = |a: IpAddr| a == ip("10.0.0.1") || a == ip("8.8.4.4");
    assert!(!site_address_unless_own(ip("10.0.0.1"), own));
    assert!(!site_address_unless_own(ip("8.8.4.4"), own));
    assert!(site_address_unless_own(ip("10.0.0.2"), own));
}

#[test]
fn wrapped_ipv4_is_checked_as_ipv4() {
    let asked = std::cell::RefCell::new(Vec::new());
    let probe = |a: IpAddr| {
        asked.borrow_mut().push(a);
        false
    };
    assert!(site_address_unless_own(ip("::ffff:8.8.8.8"), probe));
    assert!(site_address_unless_own(ip("::10.0.0.1"), probe));
    assert_eq!(*asked.borrow(), [ip("8.8.8.8"), ip("10.0.0.1")]);
    let own = |a: IpAddr| a == ip("8.8.8.8");
    assert!(!site_address_unless_own(ip("::ffff:8.8.8.8"), own));
}

#[test]
fn a_site_may_use_the_outside_address() {
    crate::transport::net::outside_addr::process()
        .note(Some(std::net::Ipv4Addr::new(45, 67, 89, 10)));
    assert!(is_site_address(ip("45.67.89.10")));
    assert!(is_own_address(ip("45.67.89.10")));
}
