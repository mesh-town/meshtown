//! A read of the shared document that fails spends no invite.

use std::collections::BTreeSet;
use std::sync::Arc;

use super::support::*;
use super::*;
use crate::members::access::failing_scan::FailingScan;
use crate::members::access::record::ACL_PREFIX;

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
    let node = failing_node(2).await;
    assert_internal_and_unspent(&node).await;
    assert_eq!(node.count("acl/admit/").await, 1);
}
