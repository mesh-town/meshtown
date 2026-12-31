//! A member excluded while its node was off learns it on the next start from the refusals of its neighbours:
//! the report says the node is excluded, not merely refused. The in-memory transport carries no close
//! reasons, so the neighbour's refusal is noted by hand, the way the handshake notes it on a real transport.

use meshtown_core::invite::redeem::RedeemError;
use meshtown_core::invite::store::IssueVerdict;
use meshtown_core::invite::ParsedInvite;
use meshtown_core::members::access::actions::{apply, MemberAction};
use meshtown_core::members::access::report::members_reply;
use meshtown_core::members::access::view::{Deny, Side};
use meshtown_core::node::{self, RunningNode};

#[path = "common/invite_nodes.rs"]
mod common;
#[path = "common/invite_deal.rs"]
mod invite_deal;
#[path = "common/managed_net.rs"]
mod managed;
#[path = "common/invite_mesh.rs"]
mod mesh;

use common::{addr_of, redeem_via, short_opts, wait_until};
use invite_deal::deal;
use managed::{
    redeem_as, start_joined, wait_both_members, wait_can_invite, wait_records_travel,
    wait_verdict_among, ManagedNet, VIEW_LIMIT,
};

const SEED: u8 = 5;

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_node_excluded_while_off_learns_it_from_refusals() {
    // given: a member that went off, then was excluded by the creator
    let net = ManagedNet::new();
    let root = net.start_root(net.base.clone()).await;
    wait_can_invite(&root).await;
    let (_dealt, invite) = deal(&root).await;
    let answer = redeem_as(SEED, &invite.head, &invite.peers)
        .await
        .expect("the invite must be redeemed");
    let member = start_joined(&invite.head, &answer, SEED, invite.peers.clone()).await;
    wait_both_members(&member, &root).await;
    let id = member.id;
    member.shutdown().await;
    let excluded = apply(&root.access, MemberAction::Exclude(id, None)).await;
    assert_eq!(excluded, Ok(true), "the creator must exclude the member");
    // when: the node starts again under the same key and the creator turns it away as excluded
    let back = start_joined(&invite.head, &answer, SEED, invite.peers.clone()).await;
    back.members
        .access()
        .note_refusal(root.id, Side::Them, Deny::Excluded);
    // then: its report says it is excluded and not just waiting for admission
    let learned = || {
        let Some(v) = back.members.access().verdicts() else {
            return false;
        };
        let reply = members_reply(
            &v,
            &back.members,
            "",
            &back.members.access().refusals(),
            None,
        );
        reply.me_excluded && !reply.me_pending
    };
    assert!(
        wait_until(VIEW_LIMIT, learned).await,
        "the node did not learn it is excluded within {VIEW_LIMIT:?}: {:?}",
        back.members.access().refusals()
    );
    back.shutdown().await;
    root.shutdown().await;
}

/// The invite of the creator, with `back` as its only address: no key within a few seconds.
async fn then_no_key(mut invite: ParsedInvite, back: &RunningNode) {
    invite.peers = vec![addr_of(back)];
    let got = redeem_via(&invite.head, &invite.peers, short_opts(&invite.head, 4)).await;
    let error = got.expect_err("an excluded admin must not hand out the key");
    assert_eq!(error, RedeemError::Expired);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_admin_excluded_while_off_gives_no_key() {
    // given: a member with the admin role and its lists on disk, which holds a second invite
    let net = ManagedNet::new();
    let root = net.start_root(net.base.clone()).await;
    wait_can_invite(&root).await;
    let (_dealt, first) = deal(&root).await;
    redeem_as(SEED, &first.head, &first.peers)
        .await
        .expect("the invite must be redeemed");
    let mut cfg = net.member_config(SEED);
    cfg.initial_peers = first.peers.clone();
    cfg.docs_store_dir = Some(scratch_store_dir());
    let member = node::start_node(cfg.clone()).await.unwrap();
    wait_both_members(&member, &root).await;
    wait_records_travel(&root, &member).await;
    let id = member.id;
    let granted = apply(&root.access, MemberAction::Grant(id)).await;
    assert_eq!(granted, Ok(true), "the creator must give the role");
    wait_can_invite(&member).await;
    let (_dealt, second) = deal(&root).await;
    let held = wait_verdict_among(&member, &second.head, &[root.id], IssueVerdict::Grant).await;
    assert!(held, "the second invite did not reach the member");
    // when: it goes off, the creator excludes it, it starts again and the creator turns it away
    member.shutdown().await;
    let excluded = apply(&root.access, MemberAction::Exclude(id, None)).await;
    assert_eq!(excluded, Ok(true), "the creator must exclude the member");
    let back = node::start_node(cfg).await.unwrap();
    wait_can_invite(&back).await;
    back.members
        .access()
        .note_refusal(root.id, Side::Them, Deny::Excluded);
    // then: it gives no key by the second invite
    then_no_key(second, &back).await;
    back.shutdown().await;
    root.shutdown().await;
}

/// A store directory of its own in the temporary directory (only its parent is created).
fn scratch_store_dir() -> std::path::PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let root = std::env::temp_dir().join(format!(
        "mesh-excluded-admin-{}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&root).expect("test temporary directory");
    root.join("docs-store")
}
