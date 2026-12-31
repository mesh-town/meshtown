//! Who the replica knows: the member list of the node, as the source of its known authors.

use std::collections::BTreeSet;
use std::sync::Arc;

use crate::members::access::view::{AccessView, Verdicts};
use crate::transport::net::sync_backend::KnownAuthors;
use crate::transport::net::PeerId;

/// The source for the replica. `root` is the creator of the network.
pub(super) fn known_authors(access: AccessView, root: PeerId) -> KnownAuthors {
    Arc::new(move || access.verdicts().and_then(|v| authors_of(&v, root)))
}

/// Members, removed nodes, admins and the creator. `None` while the list does not count this node as a member:
/// such a node still learns the list, and its first reconciliation must not be cut.
fn authors_of(v: &Verdicts, root: PeerId) -> Option<Arc<BTreeSet<PeerId>>> {
    let list = &v.ledger;
    if !list.is_member(&v.me) {
        return None;
    }
    let listed = list.admitted.iter().chain(list.excluded.keys());
    let all = listed.chain(&list.admins).chain([&root]);
    Some(Arc::new(all.copied().collect()))
}

#[cfg(test)]
#[path = "known_authors_tests.rs"]
mod tests;
