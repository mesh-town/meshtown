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

/// Runs `reclaim_default`; the result and the `route` calls made are returned. A call is refused when it
/// starts with one of the `refused` prefixes.
fn reclaim(
    default: Option<String>,
    gateway: Option<&str>,
    primary: Option<Net>,
    refused: &[&str],
) -> (bool, Vec<String>) {
    let calls = std::cell::RefCell::new(Vec::new());
    let done = reclaim_default(
        || default,
        || gateway.map(str::to_string),
        || primary,
        |args| {
            let call = args.join(" ");
            let refuse = refused.iter().any(|prefix| call.starts_with(prefix));
            calls.borrow_mut().push(call);
            match refuse {
                true => Err(std::io::Error::other("refused")),
                false => Ok(()),
            }
        },
    );
    (done.unwrap(), calls.into_inner())
}

const SCOPED: &str = "add -ifscope en0 default 192.168.1.1";
const CHANGE: &str = "change default 10.0.0.1";
const ADD: &str = "add default 10.0.0.1";

fn calls(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

#[test]
fn reclaims_missing_default_with_add() {
    let got = reclaim(Some(MISSING.to_string()), Some("utun4"), net("en0"), &[]);
    assert_eq!(got, (true, calls(&[SCOPED, ADD])));
}

#[test]
fn reclaims_physical_default_under_tunnel() {
    let got = reclaim(Some(table("en0")), Some("utun4"), net("en0"), &[]);
    assert_eq!(got, (true, calls(&[SCOPED, CHANGE])));
}

#[test]
fn scoped_add_refused_still_moves_default() {
    let got = reclaim(
        Some(table("en0")),
        Some("utun4"),
        net("en0"),
        &["add -ifscope"],
    );
    assert_eq!(got, (true, calls(&[SCOPED, CHANGE])));
}

#[test]
fn no_primary_skips_scoped_route() {
    let got = reclaim(Some(table("en0")), Some("utun4"), None, &[]);
    assert_eq!(got, (true, calls(&[CHANGE])));
}

#[test]
fn tunnel_primary_skips_scoped_route() {
    let got = reclaim(Some(table("en0")), Some("utun4"), net("utun7"), &[]);
    assert_eq!(got, (true, calls(&[CHANGE])));
}

#[test]
fn failed_change_falls_back_to_delete_add() {
    let got = reclaim(Some(table("en0")), Some("utun4"), net("en0"), &["change"]);
    let want = calls(&[SCOPED, CHANGE, "delete default", ADD]);
    assert_eq!(got, (true, want));
}

#[test]
fn leaves_own_tunnel_default() {
    let got = reclaim(Some(UTUN_ROUTE.to_string()), Some("utun4"), net("en0"), &[]);
    assert_eq!(got, (false, vec![]));
}

#[test]
fn leaves_other_tunnel_default() {
    let got = reclaim(Some(table("utun7")), Some("utun4"), net("en0"), &[]);
    assert_eq!(got, (false, vec![]));
}

#[test]
fn no_tunnel_no_reclaim() {
    let en0 = reclaim(Some(table("en0")), Some("en0"), net("en0"), &[]);
    assert_eq!(en0, (false, vec![]));
    assert_eq!(
        reclaim(Some(table("en0")), None, net("en0"), &[]),
        (false, vec![])
    );
}

#[test]
fn missing_default_add_refused_is_error() {
    let calls = std::cell::RefCell::new(Vec::new());
    let result = reclaim_default(
        || Some(MISSING.to_string()),
        || Some("utun4".to_string()),
        || None,
        |args| {
            let call = args.join(" ");
            let refuse = call.starts_with("add default");
            calls.borrow_mut().push(call);
            match refuse {
                true => Err(std::io::Error::other("File exists")),
                false => Ok(()),
            }
        },
    );
    assert!(result.is_err());
    assert_eq!(calls.into_inner(), ["add default 10.0.0.1"]);
}

#[test]
fn scoped_route_uses_primary_router() {
    let primary = Some(Net {
        iface: "en1".to_string(),
        router: "10.1.1.1".parse().unwrap(),
    });
    let got = reclaim(Some(table("en0")), Some("utun4"), primary, &[]);
    let want = calls(&["add -ifscope en1 default 10.1.1.1", CHANGE]);
    assert_eq!(got, (true, want));
}
