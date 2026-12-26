//! The pair of recent addresses that is kept for a member.
//!
//! What it does: keeps the fresh address and one earlier address, of the other kind (public or not) if
//! there is one, so that a member that changes networks keeps both its home and its outside address.
//! It also puts the addresses of a stored record in the order in which `HintBook` must receive them.
//! What it does not do: it does not store anything and does not check that an address answers.
//! Links: `peers_cache` (`remember`, `addrs`), `net_hyper::transport::hints` (`HintBook::note`).

use std::cmp::Reverse;
use std::net::SocketAddr;

use crate::transport::addr_order::is_public;
use crate::transport::net::{AddrHint, PeerAddr};

/// How many recent addresses are kept for one member.
pub(crate) const RECENT_ADDRS: usize = 2;

/// `fresh` first, then one earlier address from `known` (newest first): the first one of the other kind,
/// else the first one that differs from `fresh`.
pub(crate) fn recent_pair<A: Copy + PartialEq + Into<SocketAddr>>(fresh: A, known: &[A]) -> Vec<A> {
    let public = |a: A| is_public(a.into().ip());
    let other_kind = known.iter().find(|a| public(**a) != public(fresh));
    let earlier = other_kind.or_else(|| known.iter().find(|a| **a != fresh));
    std::iter::once(fresh).chain(earlier.copied()).collect()
}

/// Orders the hints of a record that holds up to `RECENT_ADDRS` addresses (`stored`, newest first):
/// relay, then IPv4 from old to new, then IPv6. `HintBook::note` puts the last one first.
/// A longer record (from an invite) has no freshness order and stays as it is.
pub(crate) fn order_for_noting(addr: &mut PeerAddr, stored: &[SocketAddr]) {
    if stored.len() <= RECENT_ADDRS {
        addr.hints.sort_by_key(|hint| noting_rank(hint, stored));
    }
}

fn noting_rank(hint: &AddrHint, stored: &[SocketAddr]) -> (u8, Reverse<Option<usize>>) {
    let ip = hint.ip();
    let family = ip.map_or(0, |a| 1 + u8::from(a.is_ipv6()));
    let age = ip.and_then(|a| stored.iter().position(|s| *s == a));
    (family, Reverse(age))
}

#[cfg(test)]
#[path = "recent_addrs_tests.rs"]
mod tests;
