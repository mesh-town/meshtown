use std::cell::Cell;
use std::net::IpAddr;

use super::{ensure_default, parse_default, DefaultRoute};
use crate::tunnel::service::mac::held::net::Net;

const PRESENT: &str = "   route to: default\ndestination: default\n       mask: default\n    gateway: 192.168.1.1\n  interface: en0\n      flags: <UP,GATEWAY,DONE,STATIC,PRCLONING,GLOBAL>\n";
const MISSING: &str = "route: writing to routing socket: not in table\n";

fn net(iface: &str) -> Option<Net> {
    Some(Net {
        iface: iface.to_string(),
        router: "192.168.1.1".parse().unwrap(),
    })
}

/// Runs `ensure_default` with the table text and the primary given; the router added is returned.
fn run(table: &str, primary: Option<Net>) -> Option<IpAddr> {
    let added = Cell::new(None);
    let done = ensure_default(
        || Some(table.to_string()),
        || primary,
        |ip| {
            added.set(Some(ip));
            Ok(())
        },
    );
    assert_eq!(done.unwrap(), added.get().is_some());
    added.get()
}

#[test]
fn parses_route_get_default() {
    let got = parse_default(PRESENT);
    let want = DefaultRoute {
        interface: "en0".to_string(),
        gateway: Some("192.168.1.1".to_string()),
    };
    assert_eq!(got, Some(want));
    assert_eq!(parse_default(MISSING), None);
}

#[test]
fn missing_default_is_added_from_primary() {
    let router: IpAddr = "192.168.1.1".parse().unwrap();
    assert_eq!(run(MISSING, net("en0")), Some(router));
}

#[test]
fn present_default_is_left() {
    assert_eq!(run(PRESENT, net("en0")), None);
}

#[test]
fn tunnel_primary_adds_nothing() {
    assert_eq!(run(MISSING, net("utun4")), None);
}

#[test]
fn no_primary_adds_nothing() {
    assert_eq!(run(MISSING, None), None);
}
