use std::cell::Cell;
use std::net::IpAddr;

use super::{ensure_default, parse_default, reclaim_default, DefaultRoute};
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

const UTUN_ROUTE: &str = "   route to: default\n    gateway: 10.0.0.1\n  interface: utun4\n";

fn table(iface: &str) -> String {
    format!("    gateway: 192.168.1.1\n  interface: {iface}\n")
}

/// Runs `reclaim_default`; the result and the `route` calls made are returned.
fn reclaim(
    default: Option<String>,
    gateway: Option<&str>,
    refused: &[&str],
) -> (bool, Vec<String>) {
    let calls = std::cell::RefCell::new(Vec::new());
    let done = reclaim_default(
        || default,
        || gateway.map(str::to_string),
        |args| {
            calls.borrow_mut().push(args.join(" "));
            match refused.contains(&args[0]) {
                true => Err(std::io::Error::other("refused")),
                false => Ok(()),
            }
        },
    );
    (done.unwrap(), calls.into_inner())
}

#[test]
fn reclaims_physical_default_under_tunnel() {
    let got = reclaim(Some(table("en0")), Some("utun4"), &[]);
    assert_eq!(got, (true, vec!["change default 10.0.0.1".to_string()]));
}

#[test]
fn reclaims_missing_default_when_change_and_delete_refused() {
    let (done, calls) = reclaim(
        Some(MISSING.to_string()),
        Some("utun4"),
        &["change", "delete"],
    );
    assert!(done);
    let want = [
        "change default 10.0.0.1",
        "delete default",
        "add default 10.0.0.1",
    ];
    assert_eq!(calls, want);
}

#[test]
fn leaves_own_tunnel_default() {
    let got = reclaim(Some(UTUN_ROUTE.to_string()), Some("utun4"), &[]);
    assert_eq!(got, (false, vec![]));
}

#[test]
fn leaves_other_tunnel_default() {
    let got = reclaim(Some(table("utun7")), Some("utun4"), &[]);
    assert_eq!(got, (false, vec![]));
}

#[test]
fn no_tunnel_no_reclaim() {
    assert_eq!(
        reclaim(Some(table("en0")), Some("en0"), &[]),
        (false, vec![])
    );
    assert_eq!(reclaim(Some(table("en0")), None, &[]), (false, vec![]));
}

#[test]
fn failed_change_falls_back_to_delete_add() {
    let (done, calls) = reclaim(Some(table("en0")), Some("utun4"), &["change"]);
    assert!(done);
    let want = [
        "change default 10.0.0.1",
        "delete default",
        "add default 10.0.0.1",
    ];
    assert_eq!(calls, want);
}
