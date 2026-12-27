//! The pair of recent addresses that is kept for a member.
//!
//! What it does: keeps the fresh address and one earlier address, of the other kind (public or not) if
//! there is one, so that a member that changes networks keeps both its home and its outside address.
//! What it does not do: it does not store anything and does not check that an address answers.
//! Links: `peers_cache` (`remember`), `net_hyper/transport/hints.rs` (`HintBook::worked`).

use std::net::SocketAddr;

use crate::transport::addr_order::is_public;

/// `fresh` first, then one earlier address from `known` (newest first): the first one of the other kind,
/// else the first one that differs from `fresh`.
pub(crate) fn recent_pair<A: Copy + PartialEq + Into<SocketAddr>>(fresh: A, known: &[A]) -> Vec<A> {
    let public = |a: A| is_public(a.into().ip());
    let other_kind = known.iter().find(|a| public(**a) != public(fresh));
    let earlier = other_kind.or_else(|| known.iter().find(|a| **a != fresh));
    std::iter::once(fresh).chain(earlier.copied()).collect()
}

#[cfg(test)]
#[path = "recent_addrs_tests.rs"]
mod tests;
