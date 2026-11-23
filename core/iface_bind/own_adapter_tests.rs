use super::is_own_adapter;

#[test]
fn wintun_names_are_own() {
    for name in ["wintun", "Wintun Tunnel", "WINTUN"] {
        assert!(is_own_adapter(name), "{name}");
    }
}

#[test]
fn other_vpn_names_are_not_own() {
    for name in ["utun9", "wg0", "tun0", "tap1", "Ethernet", ""] {
        assert!(!is_own_adapter(name), "{name}");
    }
}

#[test]
fn own_interface_is_known_by_address_or_name() {
    use super::{is_own_interface, OWN_TUNNEL_V4};
    use std::net::IpAddr;
    let own: IpAddr = OWN_TUNNEL_V4.into();
    let other: IpAddr = "10.8.0.2".parse().unwrap();
    assert!(is_own_interface(
        "{00000000-0000-0000-AB08-CADB462E0DFA}",
        &[own]
    ));
    assert!(is_own_interface("wintun", &[other]));
    assert!(!is_own_interface(
        "{00000000-0000-0000-AB08-CADB462E0DFA}",
        &[other]
    ));
    assert!(!is_own_interface("wg0", &[]));
}
