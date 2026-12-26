use super::tests::{events_of, ifc, ip, lan, Reading};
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

/// The events of a phone over a row of readings.
fn phone_events(row: Vec<Reading>) -> Vec<NetEvent> {
    let mut it = row.into_iter();
    let (seen, route, woke) = it.next().unwrap();
    let mut tracker = Tracker::new(&seen, route, woke, true);
    it.filter_map(|(s, r, w)| tracker.step(&s, r, w)).collect()
}

const CELLULAR: Ipv4Addr = Ipv4Addr::new(100, 64, 0, 7);

/// The own tunnel is up: the system names no route.
fn under_tunnel(mut physical: Vec<Seen>) -> Reading {
    physical.push(ifc("utun4", &[Ipv4Addr::new(10, 0, 0, 2)]));
    (physical, None, None)
}

fn on_wifi() -> Reading {
    under_tunnel(vec![ifc("en0", &[ip(5)]), ifc("pdp_ip0", &[CELLULAR])])
}

/// Airplane mode: Wi-Fi keeps a link-local address only, cellular is gone.
fn in_airplane_mode() -> Reading {
    under_tunnel(vec![ifc("en0", &[Ipv4Addr::new(169, 254, 3, 4)])])
}

#[test]
fn phone_tunnel_up_is_silent() {
    assert!(phone_events(vec![lan(), on_wifi(), lan()]).is_empty());
}

#[test]
fn phone_started_under_the_tunnel_is_silent() {
    assert!(phone_events(vec![on_wifi(), lan()]).is_empty());
}

#[test]
fn phone_system_route_wins() {
    let both = vec![ifc("en0", &[ip(5)]), ifc("en1", &[ip(7)])];
    let got = phone_events(vec![lan(), (both, Some("en1"), None)]);
    let want = Change::Route {
        from: "en0".into(),
        to: "en1".into(),
    };
    assert_eq!(got, vec![NetEvent::Changed(want)]);
}

#[test]
fn phone_wifi_to_cellular_under_the_tunnel_is_a_change() {
    let cellular = under_tunnel(vec![ifc("pdp_ip0", &[CELLULAR])]);
    let want = Change::Route {
        from: "en0".into(),
        to: "pdp_ip0".into(),
    };
    let got = phone_events(vec![on_wifi(), cellular]);
    assert_eq!(got, vec![NetEvent::Changed(want)]);
}

#[test]
fn phone_airplane_mode_under_the_tunnel_is_lost() {
    let got = phone_events(vec![on_wifi(), in_airplane_mode()]);
    assert_eq!(got, vec![NetEvent::Lost]);
}

#[test]
fn phone_back_from_airplane_mode_is_online() {
    let got = phone_events(vec![in_airplane_mode(), on_wifi()]);
    let want = Change::Online {
        route: "en0".into(),
    };
    assert_eq!(got, vec![NetEvent::Changed(want)]);
}

#[test]
fn desktop_without_route_is_still_lost() {
    assert_eq!(events_of(vec![lan(), on_wifi()]), vec![NetEvent::Lost]);
}

#[test]
fn phone_wifi_with_the_desktop_tunnel_address_is_not_lost() {
    let wifi = || vec![ifc("en0", &[OWN_TUNNEL_V4])];
    let got = phone_events(vec![(wifi(), Some("en0"), None), under_tunnel(wifi())]);
    let want = Change::Addrs {
        route: "en0".into(),
        from: vec![OWN_TUNNEL_V4],
        to: vec![Ipv4Addr::new(10, 0, 0, 2)],
    };
    assert_eq!(got, vec![NetEvent::Changed(want)]);
}
