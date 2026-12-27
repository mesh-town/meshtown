//! Tests for `path_tunnel_addr.rs`: which addresses the direct route refuses.

use std::net::SocketAddr;

use super::{tunnel_address, TunnelAddress};

fn addr(text: &str) -> SocketAddr {
    text.parse().unwrap()
}

#[test]
fn gateway_address_needs_an_exit() {
    for iface_set in [true, false] {
        assert_eq!(
            tunnel_address(addr("240.0.0.1:7300"), iface_set),
            Some(TunnelAddress::Gateway)
        );
    }
}

#[test]
fn gateway_host_with_another_port_passes() {
    for iface_set in [true, false] {
        assert_eq!(tunnel_address(addr("240.0.0.1:80"), iface_set), None);
    }
}

#[test]
fn virtual_address_is_refused_while_the_tunnel_is_up() {
    for text in [
        "198.18.0.5:443",
        "198.19.255.254:443",
        "[::ffff:198.18.0.5]:443",
    ] {
        assert_eq!(
            tunnel_address(addr(text), true),
            Some(TunnelAddress::Virtual),
            "{text}"
        );
    }
}

/// On a phone the VPN can always be on, so this case is only for a computer.
#[cfg(not(any(target_os = "ios", target_os = "android")))]
#[test]
fn virtual_address_passes_without_the_tunnel() {
    assert_eq!(tunnel_address(addr("198.18.0.5:443"), false), None);
}

#[test]
fn local_and_public_addresses_pass() {
    for text in [
        "127.0.0.1:443",
        "192.168.1.1:443",
        "198.17.255.255:443",
        "198.20.0.1:443",
    ] {
        assert_eq!(tunnel_address(addr(text), true), None, "{text}");
    }
}
