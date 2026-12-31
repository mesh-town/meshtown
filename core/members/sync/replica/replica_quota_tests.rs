//! The limits on the replica of a node: the known authors come through `SyncBackend`, and they apply
//! to a session and to a broadcast but not to the file.

use super::entry::{seal, WireEntry};
use super::ids::net_id;
use super::replica::MeshReplica;
use super::test_support::{introduce, mesh_node, temp_dir, MeshNode};
use super::wire::encode_push;
use crate::members::sync::flood::test_support::NETWORK;
use crate::transport::net::contract::replica_cases::next_event;
use crate::transport::net::contract::{must_finish, pid, secret, SEED_A, SEED_B};
use crate::transport::net::id::NodeSecret;
use crate::transport::net::mem::MemNet;
use crate::transport::net::replica::{Replica, ReplicaEvent};
use crate::transport::net::sync_backend::{Authors, SyncBackend};
use crate::transport::net::SwarmEvent;
use std::sync::Arc;

const STRANGERS: u32 = 300;
const RESERVE: usize = 256;

/// One entry of each of `STRANGERS` authors and one of node `a`.
fn crowd() -> Vec<WireEntry> {
    let id = net_id(&NETWORK);
    let stranger = |n: u32| {
        let mut bytes = [0x5a; 32];
        bytes[..4].copy_from_slice(&n.to_be_bytes());
        seal(&NodeSecret::from_bytes(&bytes), &id, b"k", b"v", 1)
    };
    let mut all: Vec<WireEntry> = (0..STRANGERS).map(stranger).collect();
    all.push(seal(&secret(SEED_A), &id, b"k", b"v", 1));
    all
}

fn net_of(node: &MeshNode) -> Arc<MeshReplica> {
    node.sync.host.open("net").expect("the net replica")
}

fn hold(replica: &MeshReplica, entries: Vec<WireEntry>) {
    let mut state = replica.lock();
    for w in entries {
        state.merge(w);
    }
}

/// Node `b` knows only node `a` and itself.
fn know_the_pair(node: &MeshNode) {
    let pair = Arc::new(Authors {
        ids: [SEED_A, SEED_B].map(|n| *pid(n).as_bytes()).into(),
        learning: false,
    });
    node.sync
        .attach_known_authors(Arc::new(move || pair.clone()));
}

async fn count(replica: &Arc<MeshReplica>) -> usize {
    must_finish(replica.scan(b"")).await.unwrap().len()
}

#[tokio::test]
async fn a_live_session_drops_strangers_over_the_reserve() {
    let net = MemNet::new();
    let a = mesh_node(&net, SEED_A, NETWORK, None).await;
    let b = mesh_node(&net, SEED_B, NETWORK, None).await;
    introduce(&a, &b);
    know_the_pair(&b);
    hold(&net_of(&a), crowd());
    let mut events = net_of(&a).subscribe();
    must_finish(net_of(&a).sync_with(pid(SEED_B)))
        .await
        .unwrap();
    // The acceptor merges before it closes the link, and the dialer waits for that.
    let synced = |e: &ReplicaEvent| matches!(e, ReplicaEvent::Synced { outcome: Ok(_), .. });
    next_event(&mut events, "Synced", synced).await;
    assert_eq!(count(&net_of(&b)).await, RESERVE + 1);
}

#[tokio::test]
async fn a_live_dial_drops_strangers_over_the_reserve() {
    let net = MemNet::new();
    let a = mesh_node(&net, SEED_A, NETWORK, None).await;
    let b = mesh_node(&net, SEED_B, NETWORK, None).await;
    introduce(&a, &b);
    know_the_pair(&b);
    hold(&net_of(&a), crowd());
    let mut events = net_of(&b).subscribe();
    must_finish(net_of(&b).sync_with(pid(SEED_A)))
        .await
        .unwrap();
    let synced = |e: &ReplicaEvent| matches!(e, ReplicaEvent::Synced { outcome: Ok(_), .. });
    next_event(&mut events, "Synced", synced).await;
    assert_eq!(count(&net_of(&b)).await, RESERVE + 1);
}

#[tokio::test]
async fn a_broadcast_has_the_same_limits() {
    let net = MemNet::new();
    let b = mesh_node(&net, SEED_B, NETWORK, None).await;
    know_the_pair(&b);
    let replica = net_of(&b);
    let msg = encode_push(&net_id(&NETWORK), crowd()).unwrap();
    replica.on_swarm(SwarmEvent::Received {
        from: pid(SEED_A),
        msg,
    });
    assert_eq!(count(&replica).await, RESERVE + 1);
}

#[tokio::test]
async fn the_file_is_read_whole() {
    let dir = temp_dir("quota").join("docs-store");
    let net = MemNet::new();
    let first = mesh_node(&net, SEED_B, NETWORK, Some(dir.clone())).await;
    hold(&net_of(&first), crowd());
    must_finish(net_of(&first).flush()).await.unwrap();
    let again = mesh_node(&MemNet::new(), SEED_B, NETWORK, Some(dir)).await;
    know_the_pair(&again);
    assert_eq!(count(&net_of(&again)).await, STRANGERS as usize + 1);
}
