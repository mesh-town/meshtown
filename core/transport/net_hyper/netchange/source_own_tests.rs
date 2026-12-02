use super::tests::{events_of, ifc, ip, lan};
use super::*;
use crate::iface_bind::OWN_TUNNEL_V4;
use std::net::Ipv4Addr;

#[test]
fn own_adapter_and_bridge_together_are_silent() {
    let both = (
        vec![
            ifc("en0", &[ip(5)]),
            ifc("wintun", &[Ipv4Addr::new(10, 0, 0, 2)]),
            ifc("bridge100", &[Ipv4Addr::new(192, 168, 64, 1)]),
        ],
        Some("wintun"),
        None,
    );
    assert!(events_of(vec![lan(), both, lan()]).is_empty());
}

#[test]
fn own_route_by_address_still_sees_the_physical_change() {
    let row = |physical: u8| {
        (
            vec![ifc("en0", &[ip(physical)]), ifc("utun7", &[OWN_TUNNEL_V4])],
            Some("utun7"),
            None,
        )
    };
    let got = events_of(vec![row(5), row(6)]);
    let want = Change::Addrs {
        route: "utun7".into(),
        from: vec![ip(5)],
        to: vec![ip(6)],
    };
    assert_eq!(got, vec![NetEvent::Changed(want)]);
}
