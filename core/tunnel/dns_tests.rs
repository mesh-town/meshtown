use super::dns::{parse_servers, parse_services, points_at_tunnel};

#[test]
fn services_skip_the_note_and_disabled_ones() {
    let text = "An asterisk (*) denotes that a network service is disabled.\nWi-Fi\n*Thunderbolt Bridge\nUSB 10/100/1000 LAN\n";
    assert_eq!(parse_services(text), ["Wi-Fi", "USB 10/100/1000 LAN"]);
}

#[test]
fn servers_are_addresses_only() {
    assert_eq!(
        parse_servers("1.1.1.1\n2606:4700:4700::1111\n"),
        ["1.1.1.1", "2606:4700:4700::1111"]
    );
    assert!(parse_servers("There aren't any DNS Servers set on Wi-Fi.\n").is_empty());
}

#[test]
fn resolver_pointing_at_the_tunnel_is_recognized() {
    assert!(points_at_tunnel("# generated\nnameserver 10.0.0.1\n"));
    assert!(!points_at_tunnel("nameserver 192.168.1.1\n"));
}
