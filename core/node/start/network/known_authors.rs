//! Who the replica knows: the member list of the node, as the source of its known authors.

use std::collections::BTreeSet;
use std::sync::Arc;

use crate::members::access::view::{AccessView, Verdicts};
use crate::transport::net::sync_backend::{Authors, KnownAuthors};
use crate::transport::net::PeerId;

/// The source for the replica. `root` is the creator of the network.
pub(super) fn known_authors(access: AccessView, root: PeerId) -> KnownAuthors {
    Arc::new(move || Arc::new(authors_of(access.verdicts().as_deref(), root)))
}

/// The creator, and every node that the list names. `learning`: there is no list yet, or it does not count
/// this node as a member, so most authors of the town can still be unknown to it.
fn authors_of(v: Option<&Verdicts>, root: PeerId) -> Authors {
    let mut ids = BTreeSet::from([*root.as_bytes()]);
    ids.extend(v.into_iter().flat_map(listed).map(|p| *p.as_bytes()));
    Authors {
        ids,
        learning: !v.is_some_and(|v| v.ledger.is_member(&v.me)),
    }
}

/// Members, removed nodes, admins and former admins. The removals that a former admin recorded stay in
/// force, so its records must still arrive.
fn listed(v: &Verdicts) -> impl Iterator<Item = &PeerId> {
    let list = &v.ledger;
    let former = &list.standing;
    let members = list.admitted.iter().chain(list.excluded.keys());
    let admins = list.admins.iter().chain(&former.hidden);
    let lost = former.frozen.keys().chain(former.lost.keys());
    members.chain(admins).chain(lost)
}

#[cfg(test)]
#[path = "known_authors_tests.rs"]
mod tests;
