//! The server lets nobody in by a revoked invite.

use super::support::*;
use super::*;
use crate::invite::open::Revoke;
use crate::members::access::tally::{tally, Exclusion, Ledger as Votes};
use crate::transport::net::facade::test_support::secret;

/// The server over a list with the invite of an admin.
async fn given_invite(ledger: Votes) -> Node {
    let node = setup_managed_node(access_with(ledger)).await;
    node.when_issued_by(me(), now() - 50, "Masha");
    node
}

/// The server revokes the invite the way an admin does.
async fn when_revoked(node: &Node) {
    let admins = node.server.record_authors();
    let done = Ledger::of(&node.list)
        .revoke(&issued().hash_hex(), now(), admins.as_ref())
        .await;
    assert_eq!(done.unwrap(), Revoke::Done);
}

#[tokio::test]
async fn revoked_invite_is_refused_as_used() {
    // given
    let node = given_invite(tally(&input_of(&[]))).await;
    when_revoked(&node).await;
    // when: a newcomer presents it
    let reply = node.when_owner_asks(&secret(7)).await;
    // then: the refusal carries no key and no admit is written
    assert_refused(reply, RedeemCode::Used);
    assert_eq!(node.count("acl/admit/").await, 0);
}

#[tokio::test]
async fn removed_member_cannot_return_by_a_revoked_invite() {
    // given: the owner was a member and an admin removed it
    let mut ledger = tally(&input_of(&[owner_id()]));
    ledger
        .excluded
        .insert(owner_id(), Exclusion::removed(me(), 10));
    let node = given_invite(ledger).await;
    when_revoked(&node).await;
    // when
    let reply = node.when_owner_asks(&secret(7)).await;
    // then: nothing lets the owner back in
    assert_refused(reply, RedeemCode::Used);
    assert_eq!(node.count("acl/admit/").await, 0);
}

#[tokio::test]
async fn invite_revoked_during_the_claim_wait_is_refused() {
    // given: the claim is placed
    let node = given_invite(tally(&input_of(&[]))).await;
    assert_eq!(node.when_claim_placed_directly().await, Ok(()));
    // when: an admin revokes before the second verdict
    when_revoked(&node).await;
    let (code, key) = node.when_settled_directly().await;
    // then
    assert_eq!(code, RedeemCode::Used);
    assert!(key.is_none());
    assert_eq!(node.count("acl/admit/").await, 0);
}
