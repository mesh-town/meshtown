use std::net::IpAddr;

use super::*;

fn net(iface: &str) -> Net {
    Net {
        iface: iface.into(),
        router: "10.0.2.2".parse::<IpAddr>().unwrap(),
    }
}

#[test]
fn parses_default_route() {
    let net = parse_default("default via 10.0.2.2 dev enp0s5 proto dhcp\n").unwrap();
    assert_eq!(net.iface, "enp0s5");
    assert_eq!(net.router, "10.0.2.2".parse::<IpAddr>().unwrap());
}

#[test]
fn no_default_gives_none() {
    assert!(parse_default("").is_none());
    assert!(parse_default("10.0.2.0/24 dev enp0s5 scope link\n").is_none());
    assert!(parse_default("default dev tun0 scope link\n").is_none());
}

#[test]
fn tun_iface_is_tunnel() {
    assert!(net("tun0").is_tunnel());
    assert!(net("mthold0").is_tunnel());
    assert!(!net("enp0s5").is_tunnel());
}

#[test]
fn first_complete_line_wins() {
    let text = "default dev tun0 scope link\ndefault via 10.0.2.2 dev enp0s5\n";
    assert_eq!(parse_default(text).unwrap().iface, "enp0s5");
}

#[test]
fn non_default_line_ignored() {
    assert!(parse_default("10.0.0.0/8 via 10.0.2.2 dev enp0s5\n").is_none());
}
