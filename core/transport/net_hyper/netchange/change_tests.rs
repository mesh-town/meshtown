//! `Display` of every `Change` names the interface and what changed.

use super::*;

fn a(d: u8) -> Ipv4Addr {
    Ipv4Addr::new(192, 168, 1, d)
}

#[test]
fn online_names_the_interface() {
    let c = Change::Online {
        route: "en0".into(),
    };
    assert_eq!(c.to_string(), "network is back on en0");
}

#[test]
fn route_names_both_interfaces() {
    let c = Change::Route {
        from: "en0".into(),
        to: "en1".into(),
    };
    assert_eq!(c.to_string(), "default route en0 -> en1");
}

#[test]
fn addrs_names_the_interface_and_both_lists() {
    let c = Change::Addrs {
        route: "en0".into(),
        from: vec![a(5)],
        to: vec![a(5), a(6)],
    };
    assert_eq!(
        c.to_string(),
        "addresses of en0 changed from [192.168.1.5] to [192.168.1.5, 192.168.1.6]"
    );
}

#[test]
fn woke_says_sleep() {
    assert_eq!(Change::Woke.to_string(), "woke from sleep");
}
