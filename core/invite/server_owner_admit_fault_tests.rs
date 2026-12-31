//! A read that fails, and a change of the network during the admission, spend no invite. A repeat gets no
//! key from a server that no longer serves.

use std::collections::BTreeSet;
use std::sync::Arc;

use bytes::Bytes;

use super::support::*;
use super::*;
use crate::invite::wire::RedeemReply;
use crate::members::access::failing_scan::FailingScan;
use crate::members::access::record::{encode, key_for, AclKind, AclValue, Via, ACL_PREFIX};
use crate::members::access::tally::tally;
use crate::transport::net::facade::test_support::{pid, secret};
use crate::transport::net::mem::MemReplica;
use crate::transport::net::ReplicaEntry;

/// The creator of the network when the server is not it.
fn creator() -> PeerId {
    pid(3)
}

fn put(mem: &MemReplica, at: u64, author: PeerId, kind: AclKind, subject: PeerId) {
    let value = AclValue {
        kind,
        subject,
        via: Via::Invite,
        made_unix: 1,
        note: String::new(),
    };
    mem.put_raw(ReplicaEntry {
        author,
        key: key_for(kind, &subject),
        value: Bytes::from(encode(&value)),
        ts_micros: at,
    });
}

/// The server is an admin; `change` arrives between the write of the admission and the recount.
async fn changed_during_admission(change: (AclKind, PeerId)) {
    let access = access_with(tally(&input_of(&[me()])));
    let node = setup_wrapped_node(access, creator(), |mem| {
        put(&mem, 1, creator(), AclKind::Admit, me());
        put(&mem, 2, creator(), AclKind::Grant, me());
        let (seen, later) = (mem.clone(), mem);
        let arrive = move || put(&later, 3, creator(), change.0, change.1);
        // The third read: the first counts, the second keeps the removals.
        Arc::new(FailingScan::new(seen, ACL_PREFIX, 3).changing(arrive))
    })
    .await;
    node.when_issued_by(me(), now(), "Masha");
    let ledger = Ledger::of(&node.list);
    let admins = BTreeSet::from([me()]);
    let (code, _) = node
        .server
        .admit_and_mark(
            &node.list,
            &ledger,
            &issued().hash_hex(),
            owner_id(),
            &admins,
        )
        .await;
    assert_eq!(code, RedeemCode::NotReady);
    assert_eq!(node.count("invite-used/").await, 0);
}

#[tokio::test]
async fn a_network_closed_during_the_admission_spends_no_invite() {
    changed_during_admission((AclKind::Close, creator())).await;
}

#[tokio::test]
async fn a_role_lost_during_the_admission_spends_no_invite() {
    changed_during_admission((AclKind::Revoke, me())).await;
}

/// The owner is a member by the document, the invite is spent, the view still shows the server as an admin.
async fn repeat_is_used(records: &[(u64, PeerId, AclKind, PeerId)]) {
    let access = access_with(tally(&input_of(&[me(), owner_id()])));
    let node = setup_rooted_node(access, creator()).await;
    node.when_issued_by(me(), now(), "Masha");
    for (at, author, kind, subject) in records {
        put(&node.mem, *at, *author, *kind, *subject);
    }
    let ledger = Ledger::of(&node.list);
    ledger.mark_used(&issued().hash_hex(), now()).await.unwrap();
    let reply: Option<RedeemReply> = node.when_owner_asks(&secret(7)).await;
    assert_refused(reply, RedeemCode::Used);
}

#[tokio::test]
async fn a_repeat_to_a_server_without_the_role_is_used() {
    repeat_is_used(&[
        (1, creator(), AclKind::Admit, me()),
        (2, creator(), AclKind::Admit, owner_id()),
        (3, me(), AclKind::Admit, owner_id()),
    ])
    .await;
}

#[tokio::test]
async fn a_repeat_in_a_closed_network_is_used() {
    repeat_is_used(&[
        (1, creator(), AclKind::Admit, me()),
        (2, creator(), AclKind::Grant, me()),
        (3, me(), AclKind::Admit, owner_id()),
        (4, creator(), AclKind::Close, creator()),
    ])
    .await;
}

/// The server over an issued invite; the `fail_at`-th read of the list records fails.
async fn failing_node(fail_at: usize) -> Node {
    let access = access_with(crate::members::access::tally::tally(&input_of(&[me()])));
    let node = setup_wrapped_node(access, me(), |shared| {
        Arc::new(FailingScan::new(shared, ACL_PREFIX, fail_at))
    })
    .await;
    node.when_issued_by(me(), now(), "Masha");
    node
}

async fn assert_internal_and_unspent(node: &Node) {
    let ledger = Ledger::of(&node.list);
    let hash = issued().hash_hex();
    let admins = BTreeSet::from([me()]);
    let (code, key) = node
        .server
        .admit_and_mark(&node.list, &ledger, &hash, owner_id(), &admins)
        .await;
    assert_eq!(code, RedeemCode::Internal);
    assert!(key.is_none());
    assert_eq!(node.count("invite-used/").await, 0);
}

#[tokio::test]
async fn a_failed_count_writes_nothing() {
    let node = failing_node(1).await;
    assert_internal_and_unspent(&node).await;
    assert_eq!(node.count("acl/admit/").await, 0);
}

#[tokio::test]
async fn a_failed_recount_spends_no_invite() {
    let node = failing_node(3).await;
    assert_internal_and_unspent(&node).await;
    assert_eq!(node.count("acl/admit/").await, 1);
}

#[tokio::test]
async fn a_failed_read_for_the_removals_writes_nothing() {
    let node = failing_node(2).await;
    assert_internal_and_unspent(&node).await;
    assert_eq!(node.count("acl/admit/").await, 0);
}
