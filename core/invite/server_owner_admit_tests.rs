//! The admission of a newcomer must take effect in the shared document before the invite is spent.

use bytes::Bytes;

use super::support::*;
use super::*;
use crate::invite::wire::RedeemReply;
use crate::members::access::record::{encode, key_for, tally_input, AclKind, AclValue, Via};
use crate::members::access::record::{ACL_PREFIX, RECORD_TIME_END_MICROS};
use crate::members::access::tally::{tally, Ledger as Votes};
use crate::members::access::view::{AccessView, Verdicts};
use crate::transport::net::facade::test_support::{pid, secret};
use crate::transport::net::ReplicaEntry;

/// The other node of the network: an admin or the creator.
fn other() -> PeerId {
    pid(3)
}

fn in_an_hour() -> u64 {
    (now() + 3_600) * 1_000_000
}

/// A server with an issued invite and the view that the test publishes later.
pub(super) async fn server_in(root: PeerId) -> (Node, AccessView) {
    let access = access_with(tally(&input_of(&[me()])));
    let node = setup_rooted_node(access.clone(), root).await;
    node.when_issued_by(me(), now(), "Masha");
    (node, access)
}

pub(super) fn given(node: &Node, ts_micros: u64, author: PeerId, kind: AclKind, subject: PeerId) {
    let value = AclValue {
        kind,
        subject,
        via: Via::Invite,
        made_unix: 1,
        note: String::new(),
    };
    node.mem.put_raw(ReplicaEntry {
        author,
        key: key_for(kind, &subject),
        value: Bytes::from(encode(&value)),
        ts_micros,
    });
}

pub(super) async fn document(node: &Node, root: PeerId) -> Votes {
    let entries = node.shared.scan(ACL_PREFIX).await.unwrap();
    tally(&tally_input(root, me(), &entries).0)
}

pub(super) fn publish(access: &AccessView, ledger: Votes) {
    access.publish(Verdicts {
        me: me(),
        ledger: std::sync::Arc::new(ledger),
        blocks: Default::default(),
    });
}

/// The server is the creator; the other admin excluded the owner at `at`.
async fn excluded_owner_at(at: u64) -> (Node, AccessView) {
    let (node, access) = server_in(me()).await;
    given(&node, 1, me(), AclKind::Admit, other());
    given(&node, 2, me(), AclKind::Grant, other());
    given(&node, 3, me(), AclKind::Admit, owner_id());
    given(&node, at, other(), AclKind::Exclude, owner_id());
    publish(&access, document(&node, me()).await);
    (node, access)
}

#[tokio::test]
async fn return_by_invite_outdates_an_exclusion_from_a_fast_clock() {
    let (node, _access) = excluded_owner_at(in_an_hour()).await;
    let reply = node.when_owner_asks(&secret(7)).await;
    assert!(matches!(reply, Some(RedeemReply::Key(_))));
    assert!(document(&node, me()).await.is_member(&owner_id()));
    assert_eq!(node.count("invite-used/").await, 1);
}

#[tokio::test]
async fn invite_stays_open_when_the_admission_has_no_effect() {
    let (node, _access) = excluded_owner_at(RECORD_TIME_END_MICROS - 1).await;
    let reply = node.when_owner_asks(&secret(7)).await;
    assert_refused(reply, RedeemCode::Excluded);
    assert_eq!(node.count("invite-used/").await, 0);
    let verdict = Ledger::of(&node.list)
        .verdict(&issued().hash_hex(), now(), None)
        .await;
    assert_eq!(verdict, IssueVerdict::Grant);
}

#[tokio::test]
async fn a_newcomer_is_let_in_by_an_admin_whose_role_is_from_a_fast_clock() {
    let (node, access) = server_in(other()).await;
    given(&node, 1, other(), AclKind::Admit, me());
    given(&node, in_an_hour(), other(), AclKind::Grant, me());
    publish(&access, document(&node, other()).await);
    let reply = node.when_owner_asks(&secret(7)).await;
    assert!(matches!(reply, Some(RedeemReply::Key(_))));
    assert!(document(&node, other()).await.is_member(&owner_id()));
}

#[tokio::test]
async fn an_admin_whose_role_is_gone_spends_no_invite() {
    // given: the document has no role of the server, the view still shows it
    let (node, access) = server_in(other()).await;
    given(&node, 1, other(), AclKind::Admit, me());
    let mut stale = document(&node, other()).await;
    stale.admins.insert(me());
    publish(&access, stale);
    // when
    let reply = node.when_owner_asks(&secret(7)).await;
    // then
    assert_refused(reply, RedeemCode::NotReady);
    assert_eq!(node.count("invite-used/").await, 0);
}

/// The server is a plain node of a network that `other` created; its view still shows it as an admin.
async fn stale_admin(records: &[(u64, AclKind, PeerId)]) -> Node {
    let (node, access) = server_in(other()).await;
    for (ts, kind, subject) in records {
        given(&node, *ts, other(), *kind, *subject);
    }
    let mut stale = document(&node, other()).await;
    stale.admins.insert(me());
    stale.closed = None;
    publish(&access, stale);
    node
}

async fn assert_not_ready_and_unspent(node: &Node, admits: usize) {
    let reply = node.when_owner_asks(&secret(7)).await;
    assert_refused(reply, RedeemCode::NotReady);
    assert_eq!(node.count("invite-used/").await, 0);
    assert_eq!(node.count("acl/admit/").await, admits);
}

#[tokio::test]
async fn a_server_outside_the_list_spends_no_invite() {
    let node = stale_admin(&[]).await;
    assert_not_ready_and_unspent(&node, 0).await;
}

#[tokio::test]
async fn a_closed_network_spends_no_invite() {
    let node = stale_admin(&[
        (1, AclKind::Admit, me()),
        (2, AclKind::Grant, me()),
        (3, AclKind::Close, other()),
    ])
    .await;
    assert_not_ready_and_unspent(&node, 1).await;
}

#[tokio::test]
async fn a_repeat_after_an_admission_without_effect_is_used() {
    // given: the admission has no effect and another node spends the invite
    let (node, access) = excluded_owner_at(RECORD_TIME_END_MICROS - 1).await;
    assert_refused(node.when_owner_asks(&secret(7)).await, RedeemCode::Excluded);
    given(&node, 4, me(), AclKind::Admit, owner_id());
    let ledger = Ledger::of(&node.list);
    ledger.mark_used(&issued().hash_hex(), now()).await.unwrap();
    // the view has not seen the exclusion
    publish(&access, tally(&input_of(&[me(), owner_id()])));
    // when, then
    let reply = node.when_owner_asks(&secret(7)).await;
    assert_refused(reply, RedeemCode::Used);
}

#[tokio::test]
async fn an_invite_does_not_rewrite_the_admission_of_a_member() {
    let (node, access) = server_in(me()).await;
    given(&node, 1, me(), AclKind::Admit, owner_id());
    given(&node, 2, me(), AclKind::Grant, owner_id());
    publish(&access, document(&node, me()).await);
    let reply = node.when_owner_asks(&secret(7)).await;
    assert!(matches!(reply, Some(RedeemReply::Key(_))));
    assert!(document(&node, me()).await.is_admin(&owner_id()));
}

/// The owner was an admin of the server's network, excluded a node, and the server excluded the owner.
async fn owner_that_removed_a_node() -> Node {
    let (node, access) = server_in(me()).await;
    given(&node, 1, me(), AclKind::Admit, owner_id());
    given(&node, 2, me(), AclKind::Grant, owner_id());
    given(&node, 3, me(), AclKind::Admit, other());
    given(&node, 4, owner_id(), AclKind::Exclude, other());
    given(&node, 5, me(), AclKind::Exclude, owner_id());
    publish(&access, document(&node, me()).await);
    node
}

#[tokio::test]
async fn a_return_by_invite_keeps_out_the_nodes_the_owner_removed() {
    let node = owner_that_removed_a_node().await;
    let reply = node.when_owner_asks(&secret(7)).await;
    assert!(matches!(reply, Some(RedeemReply::Key(_))));
    let now = document(&node, me()).await;
    assert!(now.is_member(&owner_id()));
    assert!(!now.is_member(&other()));
    assert_eq!(now.excluded[&other()].by, me());
}

#[tokio::test]
async fn a_return_that_cannot_keep_them_out_leaves_the_invite_open() {
    // given: the own record under the key of the copy is at the end of record time
    let node = owner_that_removed_a_node().await;
    node.mem.put_raw(ReplicaEntry {
        author: me(),
        key: key_for(AclKind::Exclude, &other()),
        value: Bytes::new(),
        ts_micros: RECORD_TIME_END_MICROS - 1,
    });
    // when
    let reply = node.when_owner_asks(&secret(7)).await;
    // then
    assert_refused(reply, RedeemCode::Excluded);
    assert_eq!(node.count("invite-used/").await, 0);
    let now = document(&node, me()).await;
    assert!(!now.is_member(&owner_id()));
    assert!(!now.is_member(&other()));
}
