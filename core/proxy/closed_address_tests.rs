use std::net::{IpAddr, Ipv4Addr};

use super::{closed_for_local_net, is_closed, kind_of_client};
use crate::proxy::open::ClientKind;
use crate::web_gui::auth::iface_gate::{IfaceView, ViewAddr};

fn ip(text: &str) -> IpAddr {
    text.parse().unwrap()
}

#[test]
fn local_net_table() {
    let nobody = |_| false;
    for address in [
        "127.0.0.1",
        "127.0.0.2",
        "::1",
        "::ffff:127.0.0.1",
        "0.0.0.0",
        "::",
        "fe80::1",
        "febf::1",
    ] {
        assert!(closed_for_local_net(ip(address), None, nobody), "{address}");
    }
    for address in ["192.168.1.1", "2001:4860:4860::8888", "fec0::1"] {
        assert!(
            !closed_for_local_net(ip(address), None, nobody),
            "{address}"
        );
    }

    let own = |_| true;
    let arrived = Some(ip("192.168.1.1"));
    for address in ["192.168.1.1", "::ffff:192.168.1.1"] {
        assert!(
            !closed_for_local_net(ip(address), arrived, own),
            "{address}"
        );
    }
    for address in ["10.0.0.1", "127.0.0.1"] {
        assert!(closed_for_local_net(ip(address), arrived, own), "{address}");
    }
    assert!(closed_for_local_net(ip("192.168.1.1"), None, own));
}

/// Two networks of this computer: `192.168.1.1/24` and `10.0.0.1/24`.
fn two_networks() -> IfaceView {
    let addr = |name: &str, ip: [u8; 4]| ViewAddr {
        name: name.to_string(),
        ip: Ipv4Addr::from(ip),
        prefix: 24,
        broadcast: true,
    };
    IfaceView {
        addrs: vec![addr("home", [192, 168, 1, 1]), addr("guest", [10, 0, 0, 1])],
        default_ip: None,
        forwarding: false,
    }
}

#[test]
fn arrival_counts_only_in_the_network_of_the_client() {
    let view = two_networks();
    let kind = |client: &str, local: Option<&str>| kind_of_client(&view, ip(client), local.map(ip));
    let with = |arrived: &str| ClientKind::LocalNet {
        arrived: Some(ip(arrived)),
    };
    let without = ClientKind::LocalNet { arrived: None };
    let home = Some("192.168.1.1");

    assert_eq!(kind("192.168.1.7", home), with("192.168.1.1"));
    assert_eq!(kind("::ffff:192.168.1.7", home), with("192.168.1.1"));
    assert_eq!(
        kind("192.168.1.7", Some("::ffff:192.168.1.1")),
        with("192.168.1.1")
    );
    assert_eq!(kind("10.0.0.7", home), without);
    assert_eq!(kind("172.16.5.5", home), with("192.168.1.1"));
    assert_eq!(kind("192.168.1.7", Some("172.16.0.1")), without);
    assert_eq!(kind("172.16.5.5", Some("172.16.0.1")), without);
    assert_eq!(kind("192.168.1.7", None), without);
    assert_eq!(kind("fe80::1", home), without);
    assert_eq!(kind("127.0.0.1", home), ClientKind::Usual);
    assert_eq!(kind("::ffff:127.0.0.1", home), ClientKind::Usual);
}

#[test]
fn closed_addresses_follow_the_kind_of_the_client() {
    let loopback = ip("127.0.0.1");
    assert!(!is_closed(ClientKind::Usual, loopback));
    assert!(!is_closed(ClientKind::Direct, loopback));
    assert!(is_closed(ClientKind::Outside, ip("10.0.0.1")));
    assert!(is_closed(ClientKind::OutsideMember, ip("10.0.0.1")));
    let local_net = ClientKind::LocalNet { arrived: None };
    assert!(is_closed(local_net, loopback));
    assert!(!is_closed(local_net, ip("93.184.216.34")));
}
