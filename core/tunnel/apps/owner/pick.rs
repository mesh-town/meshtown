//! Choosing the row of a connection table: kept apart from the system calls so it is tested everywhere.

#![cfg_attr(not(windows), allow(dead_code))]

use std::net::{IpAddr, SocketAddr};

/// One row of a table: the local end and the owner (a process id, or a socket inode on Linux).
pub(super) struct Row<Id = u32> {
    pub(super) addr: IpAddr,
    pub(super) port: u16,
    pub(super) pid: Id,
}

/// An IPv4 address as a dual-stack socket sees it: `::ffff:a.b.c.d`.
fn mapped(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V4(v4) => IpAddr::V6(v4.to_ipv6_mapped()),
        v6 => v6,
    }
}

/// How well a row's address fits the local address `src`; a lower rank is a better fit.
fn rank(row: IpAddr, src: IpAddr) -> Option<u8> {
    if row == src || row == mapped(src) {
        return Some(0);
    }
    if !row.is_unspecified() {
        return None;
    }
    // A wildcard of the source's own family, then a dual-stack `::` that also serves an IPv4 source.
    Some(if src.is_ipv4() == row.is_ipv4() { 1 } else { 2 }).filter(|r| *r == 1 || src.is_ipv4())
}

/// The process id that owns the local end `src`, from the rows of the IPv4 and IPv6 tables together, whatever
/// their order. Rows of process 0 (connections in `TIME_WAIT` belong to nobody) are skipped. The best fit wins:
/// the exact address (also as `::ffff:a.b.c.d`), then a wildcard of the source's own family, then `::` for an
/// IPv4 source; among equals the first row.
pub(super) fn pick_owner<Id: Copy + Default + PartialEq>(
    src: SocketAddr,
    rows: &[Row<Id>],
) -> Option<Id> {
    rows.iter()
        .filter(|r| r.port == src.port() && r.pid != Id::default())
        .filter_map(|r| rank(r.addr, src.ip()).map(|rank| (rank, r.pid)))
        .min_by_key(|(rank, _)| *rank)
        .map(|(_, pid)| pid)
}

#[cfg(test)]
#[path = "win_table_tests.rs"]
mod win_table_tests;
