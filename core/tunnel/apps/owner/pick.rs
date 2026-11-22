//! Choosing the row of a connection table: kept apart from the system calls so it is tested everywhere.

#![cfg_attr(not(windows), allow(dead_code))]

use std::net::{IpAddr, Ipv6Addr, SocketAddr};

/// One row of a table: the local end and the owner.
pub(super) struct Row {
    pub(super) addr: IpAddr,
    pub(super) port: u16,
    pub(super) pid: u32,
}

/// How well a row's address fits the local address `src`: exact, a wildcard that covers it, or not at all.
#[derive(PartialEq, Eq)]
enum Fit {
    Exact,
    Wildcard,
    No,
}

/// An IPv4 address as a dual-stack socket sees it: `::ffff:a.b.c.d`.
fn mapped(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V4(v4) => IpAddr::V6(v4.to_ipv6_mapped()),
        v6 => v6,
    }
}

fn fit(row: IpAddr, src: IpAddr) -> Fit {
    if row == src || row == mapped(src) {
        return Fit::Exact;
    }
    let covers =
        row.is_unspecified() && (src.is_ipv4() == row.is_ipv4() || row == Ipv6Addr::UNSPECIFIED);
    if covers {
        Fit::Wildcard
    } else {
        Fit::No
    }
}

/// The process id that owns the local end `src`, from the rows of the IPv4 and IPv6 tables together. Rows of
/// process 0 (connections in `TIME_WAIT` belong to nobody) are skipped. A row of the exact address wins over one
/// bound to the unspecified address; an IPv4 source is also looked for as a mapped address and in a dual-stack
/// socket bound to `::`.
pub(super) fn pick_owner(src: SocketAddr, rows: &[Row]) -> Option<u32> {
    let mine = rows.iter().filter(|r| r.port == src.port() && r.pid != 0);
    let mut wildcard = None;
    for row in mine {
        match fit(row.addr, src.ip()) {
            Fit::Exact => return Some(row.pid),
            Fit::Wildcard => wildcard = wildcard.or(Some(row.pid)),
            Fit::No => {}
        }
    }
    wildcard
}

#[cfg(test)]
#[path = "win_table_tests.rs"]
mod win_table_tests;
