//! Test of the owner path's last phase when the access view has no published verdicts: no admin list, so
//! no admit record and no mark. The fixture is in `server_owner_support.rs`.

use super::support::*;
use super::*;
use crate::members::access::tally::tally;
use crate::members::access::view::AccessView;
use crate::transport::net::facade::test_support::pid;

#[tokio::test]
async fn settle_without_admin_verdicts_answers_not_ready() {
    // given: a server whose access view has no verdicts, over a list with one issued invite
    let node = setup_node(AccessView::open()).await;
    // when: the last phase runs directly (the earlier checks would refuse first)
    let (code, key) = node.when_settled_directly().await;
    // then: not ready, no key, nothing written, the invite unspent
    assert_eq!((code, key.is_none()), (RedeemCode::NotReady, true));
    node.then_invite_unspent().await;
}

/// A managed network where the server `me()` is the admin and `pid(5)` is a plain member.
async fn managed_node() -> Node {
    let members = [me(), owner_id(), pid(5)];
    setup_managed_node(access_with(tally(&input_of(&members)))).await
}

#[tokio::test]
async fn settle_counts_only_admin_issue_records() {
    // given: the only issue record of the invite is written by a plain member
    let node = managed_node().await;
    node.when_issued_by(pid(5), now(), "Mallory");
    // when: the last phase runs directly
    let (code, key) = node.when_settled_directly().await;
    // then: refused, no key, no admit and no used mark
    assert_eq!((code, key.is_none()), (RedeemCode::NotFromAdmin, true));
    assert_eq!(node.count("acl/admit/").await, 0);
    assert_eq!(node.count("invite-used/").await, 0);
}

#[tokio::test]
async fn settle_ignores_a_claim_of_a_non_admin() {
    // given: an admin's issue record and a live claim of a stranger with a smaller id than the server's
    let node = managed_node().await;
    node.when_issued_by(me(), now(), "Masha");
    node.when_claimed_by(stranger_before_me());
    // when: the last phase runs directly
    let (code, key) = node.when_settled_directly().await;
    // then: the claim does not make the server yield
    assert_eq!((code, key.is_some()), (RedeemCode::Ok, true));
    assert_eq!(node.count("acl/admit/").await, 1);
}

#[tokio::test]
async fn claim_without_admin_verdicts_answers_not_ready() {
    // given: a server whose access view has no verdicts, over a list with one issued invite
    let node = setup_node(AccessView::open()).await;
    // when: the first phase runs directly
    let result = node.when_claim_placed_directly().await;
    // then: not ready, and no claim is written
    assert_eq!(result, Err(RedeemCode::NotReady));
    assert_eq!(node.count("invite-claim/").await, 0);
}

#[tokio::test]
async fn claim_with_admin_verdicts_writes_the_claim() {
    // given: a managed network where the server is the admin and issued the invite
    let node = managed_node().await;
    node.when_issued_by(me(), now(), "Masha");
    // when: the first phase runs directly
    let result = node.when_claim_placed_directly().await;
    // then: granted, and the claim is written
    assert_eq!(result, Ok(()));
    assert_eq!(node.count("invite-claim/").await, 1);
}

#[tokio::test]
async fn claim_counts_only_admin_issue_records() {
    // given: the only issue record of the invite is written by a plain member
    let node = managed_node().await;
    node.when_issued_by(pid(5), now(), "Mallory");
    // when: the first phase runs directly
    let result = node.when_claim_placed_directly().await;
    // then: refused, and no claim is written
    assert_eq!(result, Err(RedeemCode::NotFromAdmin));
    assert_eq!(node.count("invite-claim/").await, 0);
}
