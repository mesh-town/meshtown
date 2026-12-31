//! The decisions of a former admin on live nodes: loopback, one creator and two more nodes, the list consulted.
//!
//! What it does: the creator takes the admin role from a node, that node withdraws its old removal as a changed
//! program can, and the lists of the other nodes stay as they were, also after a restart; a node that gets the role
//! back decides again.
//! What it doesn't do: no records with a chosen time (the unit tests of `members::access` write them), no web
//! layer and no older version of the program.

#[path = "common/invite_nodes.rs"]
mod common;
#[path = "common/invite_group.rs"]
mod group;
#[path = "common/managed_net.rs"]
mod managed;
#[path = "common/invite_mesh.rs"]
mod mesh;

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::Duration;

use meshtown_core::members::access::actions::{apply, MemberAction};
use meshtown_core::members::access::record::{exclude_key, withdraw, AclKind};
use meshtown_core::node::{self, NodeConfig, RunningNode};
use meshtown_core::transport::net::{NodeSecret, PeerId};
use tokio::time::{sleep, timeout};

use common::{eventually_within, introduce, wait_members};
use group::{admit, mesh as admin_mesh};
use managed::{wait_records_travel, ManagedNet};

/// The external deadline of one wait.
const LIMIT: Duration = Duration::from_secs(20);
/// The seed of the member with a store on disk.
const KEPT_SEED: u8 = 60;
/// The seeds of the members that are removed; no node runs under them.
const REMOVED_SEED: u8 = 61;
const REMOVED_LATER_SEED: u8 = 62;

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn former_admin_records_do_not_reach_the_list() {
    // given: the former admin removed a member while it had the role
    let net = ManagedNet::new();
    let nodes = admin_mesh(&net, 3).await;
    let [creator, former, other] = &nodes[..] else {
        panic!("three nodes");
    };
    let removed = peer(REMOVED_SEED);
    given_former_admin(creator, former, other, removed).await;
    let before = [list_of(creator).await, list_of(other).await];
    assert_eq!(
        before[0], before[1],
        "the lists differ before the withdrawal"
    );
    // when: it withdraws that removal
    withdraw_removal(former, removed, &[creator, other]).await;
    // then
    let after = [list_of(creator).await, list_of(other).await];
    assert_eq!(after, before);
    assert!(!after[0].members.contains(&removed));
    shut(nodes).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn former_admin_regains_the_role() {
    // given: a former admin and a member that nobody removed
    let net = ManagedNet::new();
    let nodes = admin_mesh(&net, 3).await;
    let [creator, former, other] = &nodes[..] else {
        panic!("three nodes");
    };
    given_former_admin(creator, former, other, peer(REMOVED_SEED)).await;
    let removed_later = peer(REMOVED_LATER_SEED);
    admit(creator, removed_later).await;
    eventually("the member is known", || is_member(former, removed_later)).await;
    eventually("the member is known", || is_member(other, removed_later)).await;
    // when: the creator gives the role back and the node removes that member
    act(creator, MemberAction::Grant(former.id)).await;
    eventually("the role is back", || is_admin(former, former.id)).await;
    act(former, MemberAction::Exclude(removed_later, None)).await;
    // then: the new decision counts at every node, and the lists are the same
    for node in &nodes {
        eventually("the member is out", || !is_member(node, removed_later)).await;
        eventually("the role is seen", || is_admin(node, former.id)).await;
    }
    let want = list_of(creator).await;
    assert_eq!(list_of(former).await, want);
    assert_eq!(list_of(other).await, want);
    shut(nodes).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn freeze_survives_a_restart() {
    // given: a member with a store on disk that received the withdrawal of a former admin
    let net = ManagedNet::new();
    let mut nodes = admin_mesh(&net, 2).await;
    let cfg = kept_config(&net);
    nodes.push(start_kept(&nodes, &cfg).await);
    let [creator, former, kept] = &nodes[..] else {
        panic!("three nodes");
    };
    let removed = peer(REMOVED_SEED);
    given_former_admin(creator, former, kept, removed).await;
    withdraw_removal(former, removed, &[creator, kept]).await;
    let before = list_of(kept).await;
    let author = former.id;
    // when: it restarts and meets nobody
    shut(nodes).await;
    let kept = node::start_node(cfg).await.unwrap();
    // then: the store alone gives the same list
    assert_eq!(list_of(&kept).await, before);
    assert!(has_withdrawal(&kept, author, removed).await);
    assert!(!before.members.contains(&removed));
    kept.shutdown().await;
}

// ---- helpers ----

/// What a person sees in the list: who is a member and who is an admin.
#[derive(Debug, PartialEq, Eq)]
struct List {
    members: BTreeSet<PeerId>,
    admins: BTreeSet<PeerId>,
}

/// The list of `node`, counted now.
async fn list_of(node: &RunningNode) -> List {
    let counted = timeout(LIMIT, node.access.refresh()).await;
    let ledger = counted.expect("recompute in time").unwrap().ledger.clone();
    let members = ledger.admitted.iter().filter(|p| ledger.is_member(p));
    List {
        members: members.copied().collect(),
        admins: ledger.admins.clone(),
    }
}

/// The permanent key of a member that never runs.
fn peer(seed: u8) -> PeerId {
    NodeSecret::from_bytes(&[seed; 32]).peer_id()
}

fn is_member(node: &RunningNode, who: PeerId) -> bool {
    let seen = node.members.access().verdicts();
    seen.is_some_and(|v| v.ledger.is_member(&who))
}

fn is_admin(node: &RunningNode, who: PeerId) -> bool {
    let seen = node.members.access().verdicts();
    seen.is_some_and(|v| v.ledger.is_admin(&who))
}

/// `former` removes `removed`, then the creator takes the role from `former`; every node knows both.
async fn given_former_admin(
    creator: &RunningNode,
    former: &RunningNode,
    other: &RunningNode,
    removed: PeerId,
) {
    let all = [creator, former, other];
    wait_records_travel(creator, former).await;
    wait_records_travel(creator, other).await;
    wait_records_travel(former, other).await;
    admit(creator, removed).await;
    for node in all {
        eventually("the member is known", || is_member(node, removed)).await;
        eventually("the admin is known", || is_admin(node, former.id)).await;
    }
    act(former, MemberAction::Exclude(removed, None)).await;
    for node in all {
        eventually("the member is out", || !is_member(node, removed)).await;
    }
    act(creator, MemberAction::Revoke(former.id)).await;
    for node in all {
        eventually("the role is gone", || !is_admin(node, former.id)).await;
    }
}

/// `former` withdraws its removal of `removed` past the checks of an action; every node of `seen_by` gets the record.
async fn withdraw_removal(former: &RunningNode, removed: PeerId, seen_by: &[&RunningNode]) {
    let replica = former.domains.shared_replica();
    let written = withdraw(replica.as_ref(), AclKind::Exclude, removed).await;
    assert!(written.unwrap(), "there was a removal to withdraw");
    for node in seen_by {
        let arrived = async {
            while !has_withdrawal(node, former.id, removed).await {
                sleep(Duration::from_millis(50)).await;
            }
        };
        let done = timeout(LIMIT, arrived).await;
        done.expect("the withdrawal must arrive");
    }
}

/// Whether `node` holds the withdrawn removal of `removed` by `author`; only a scan shows withdrawn records.
async fn has_withdrawal(node: &RunningNode, author: PeerId, removed: PeerId) -> bool {
    let replica = node.domains.shared_replica();
    let found = replica.scan(&exclude_key(&removed)).await.unwrap();
    found.iter().any(|e| e.author == author && e.is_tombstone())
}

/// The config of a member that keeps its lists on disk.
fn kept_config(net: &ManagedNet) -> NodeConfig {
    let mut cfg = net.member_config(KEPT_SEED);
    cfg.docs_store_dir = Some(scratch_store_dir());
    cfg
}

/// A store directory of its own in the temporary directory (only its parent is created).
fn scratch_store_dir() -> PathBuf {
    let name = format!("mesh-former-admin-{}", std::process::id());
    let root = std::env::temp_dir().join(name);
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("test temporary directory");
    root.join("docs-store")
}

/// Starts the member of `cfg`, admitted by the creator (the first of `nodes`) and introduced to every node.
async fn start_kept(nodes: &[RunningNode], cfg: &NodeConfig) -> RunningNode {
    admit(&nodes[0], peer(KEPT_SEED)).await;
    let kept = node::start_node(cfg.clone()).await.unwrap();
    for node in nodes {
        introduce(node, &kept).await;
        wait_members(node, &kept).await;
    }
    kept
}

async fn eventually(what: &str, cond: impl Fn() -> bool) {
    eventually_within(LIMIT, what, cond).await;
}

/// Applies a member action on `node` and requires that it changed the list.
async fn act(node: &RunningNode, action: MemberAction) {
    let changed = timeout(LIMIT, apply(&node.access, action)).await;
    assert_eq!(changed.expect("the action in time"), Ok(true));
}

async fn shut(nodes: Vec<RunningNode>) {
    for node in nodes {
        node.shutdown().await;
    }
}
