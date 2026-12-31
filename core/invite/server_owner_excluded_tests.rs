//! Tests of the invite server's owner path when the server itself is excluded from the membership list:
//! it hands out no key to anybody, including the computer it runs on, and the refusal is retryable.
//! Also the refusal code the owner path gives for each verdict of the membership view.
//! The fixture and the helpers are in `server_owner_support.rs`.

use super::admit_tests::{document, given, publish, server_in};
use super::support::*;
use super::*;
use crate::invite::wire::RedeemReply;
use crate::members::access::record::AclKind;
use crate::members::access::tally::{tally, Exclusion, Ledger as Votes};
use crate::members::access::view::{AccessView, Side};
use crate::transport::net::facade::test_support::{pid, secret};

mod owner_code_of_the_verdict {
    use super::*;

    #[test]
    fn return_cases_go_on() {
        // given / when / then: no refusal for a member or an unknown key
        for case in [Ok(()), Err(Deny::Unlisted)] {
            assert_eq!(owner_code(case), None, "{case:?} must let the owner go on");
        }
    }

    #[test]
    fn excluded_stays_final() {
        assert_eq!(owner_code(Err(Deny::Excluded)), Some(RedeemCode::Excluded));
    }

    #[test]
    fn own_block_and_leaving_stay_retryable() {
        for case in [Deny::Blocked, Deny::Left, Deny::Refused] {
            assert_eq!(
                owner_code(Err(case)),
                Some(RedeemCode::NotReady),
                "{case:?} must be a retryable refusal"
            );
        }
    }
}

/// A ledger of a network where the server is a member that the others excluded.
fn excluded_server_ledger(members: &[PeerId]) -> Votes {
    let mut ledger = tally(&input_of(members));
    ledger.excluded.insert(me(), Exclusion::removed(pid(3), 10));
    ledger
}

#[tokio::test]
async fn an_excluded_server_answers_not_ready() {
    // given: the server is excluded and a foreign newcomer presents the invite
    let node = setup_node(access_with(excluded_server_ledger(&[
        me(),
        pid(3),
        owner_id(),
    ])))
    .await;
    // when
    let reply = node.when_owner_asks(&secret(7)).await;
    // then: a retryable refusal, nothing is written, the invite is still good
    assert_refused(reply, RedeemCode::NotReady);
    node.then_invite_unspent().await;
}

#[tokio::test]
async fn an_excluded_server_answers_not_ready_to_its_own_key() {
    // given: the server is excluded and the owner is the server's own key
    let node = setup_node(access_with(excluded_server_ledger(&[me(), pid(3)]))).await;
    // when: the computer the server runs on presents the invite under its own key
    let reply = node.when_owner_asks(&secret(2)).await;
    // then: the server does not hand out the key to itself either
    assert_refused(reply, RedeemCode::NotReady);
    node.then_invite_unspent().await;
}

/// A network of `root`, a second admin `pid(3)` and a member `pid(4)`; the server `me` is an admin. The
/// server holds the invite and its view is the tally of the records.
async fn server_of_two_admins(root: PeerId) -> (Node, AccessView) {
    let (node, access) = server_in(root).await;
    let second = if root == me() { pid(3) } else { me() };
    for (at, kind, subject) in [
        (1, AclKind::Admit, second),
        (2, AclKind::Grant, second),
        (3, AclKind::Admit, pid(4)),
    ] {
        given(&node, at, root, kind, subject);
    }
    publish(&access, document(&node, root).await);
    (node, access)
}

fn turn_away(access: &AccessView, peer: PeerId) {
    access.note_refusal(peer, Side::Them, Deny::Excluded);
}

fn assert_key(reply: Option<RedeemReply>) {
    assert!(
        matches!(reply, Some(RedeemReply::Key(_))),
        "expected the key, got {reply:?}"
    );
}

#[tokio::test]
async fn a_server_refused_by_an_admin_answers_not_ready() {
    let (node, access) = server_of_two_admins(pid(3)).await;
    turn_away(&access, pid(3));
    let reply = node.when_owner_asks(&secret(7)).await;
    assert_refused(reply, RedeemCode::NotReady);
    assert_eq!(node.count("invite-used/").await, 0);
    assert_eq!(node.count("invite-claim/").await, 0);
    assert_eq!(node.count("acl/admit/").await, 2);
}

#[tokio::test]
async fn a_server_refused_by_a_member_gives_the_key() {
    let (node, access) = server_of_two_admins(pid(3)).await;
    turn_away(&access, pid(4));
    assert_key(node.when_owner_asks(&secret(7)).await);
}

#[tokio::test]
async fn the_creator_believes_no_refusal() {
    let (node, access) = server_of_two_admins(me()).await;
    turn_away(&access, pid(3));
    assert_key(node.when_owner_asks(&secret(7)).await);
}

#[tokio::test]
async fn a_refusal_during_the_wait_stops_the_key() {
    // given: a server past the first checks
    let (node, access) = server_of_two_admins(pid(3)).await;
    let admitted = node.count("acl/admit/").await;
    // when: an admin turns it away before the last phase
    turn_away(&access, pid(3));
    let (code, key) = node.when_settled_directly().await;
    // then: no key, no record of the newcomer, no mark of the invite
    assert_eq!(code, RedeemCode::NotReady);
    assert!(key.is_none());
    assert_eq!(node.count("acl/admit/").await, admitted);
    assert_eq!(node.count("invite-used/").await, 0);
}

/// The plan of the admission cannot let in a node that left: no record of it stays.
#[tokio::test]
async fn a_node_that_left_gets_no_admission_record() {
    let (node, _) = server_of_two_admins(me()).await;
    given(&node, 4, me(), AclKind::Admit, owner_id());
    given(&node, 5, owner_id(), AclKind::Exclude, owner_id());
    let admitted = node.count("acl/admit/").await;
    let (code, key) = node.when_settled_directly().await;
    assert_eq!(code, RedeemCode::Excluded);
    assert!(key.is_none());
    assert_eq!(node.count("acl/admit/").await, admitted);
}
