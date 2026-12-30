//! Periodic reconciliation of a replica with its topic neighbors: it brings an entry the live broadcast did not deliver,
//! and only the node with the smaller `PeerId` starts it.

use super::super::entry::seal;
use super::super::ids::net_id;
use super::super::replica::MeshReplica;
use super::super::replica_sync::resync_delay;
use super::super::test_support::{introduce, mesh_node, MeshNode};
use crate::members::sync::flood::test_support::NETWORK;
use crate::transport::net::contract::replica_cases::{is_remote, next_event};
use crate::transport::net::contract::{must_finish, pid, secret, SEED_A, SEED_B};
use crate::transport::net::error::NetResult;
use crate::transport::net::id::PeerId;
use crate::transport::net::idle;
use crate::transport::net::mem::MemNet;
use crate::transport::net::replica::{Replica, ReplicaEvent};
use crate::transport::net::stream::BoxFuture;
use crate::transport::net::sync_backend::SyncBackend;
use crate::transport::net::{Membership, SwarmEvent};
use bytes::Bytes;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{broadcast, watch};
use tokio::time::{sleep, Instant};

type Events = broadcast::Receiver<ReplicaEvent>;

async fn net_replica(node: &MeshNode) -> Arc<dyn Replica> {
    must_finish(node.sync.open_replica("net"))
        .await
        .expect("the net replica")
}

/// Two nodes that are topic neighbors after one explicit reconciliation; returns `(low, high)` by `PeerId`.
async fn neighbors(net: &Arc<MemNet>) -> (MeshNode, MeshNode) {
    let (a, b) = (
        mesh_node(net, SEED_A, NETWORK, None).await,
        mesh_node(net, SEED_B, NETWORK, None).await,
    );
    introduce(&a, &b);
    let (low, high) = match pid(SEED_A).as_bytes() < pid(SEED_B).as_bytes() {
        true => (a, b),
        false => (b, a),
    };
    let (rl, rh) = (net_replica(&low).await, net_replica(&high).await);
    must_finish(rh.start_sync()).await.unwrap();
    let mut events = rl.subscribe();
    must_finish(rl.sync_with(pid_of(&high))).await.unwrap();
    let up = |e: &ReplicaEvent| matches!(e, ReplicaEvent::Neighbor { up: true, .. });
    next_event(&mut events, "Neighbor up", up).await;
    sleep(secs(1)).await;
    (low, high)
}

fn pid_of(node: &MeshNode) -> PeerId {
    node.sync.host.open("net").unwrap().me()
}

/// Merges an entry of `author` into `node`'s replica without a live broadcast.
fn quiet_entry(node: &MeshNode, author: u8, key: &[u8]) {
    let w = seal(&secret(author), &net_id(&NETWORK), key, b"v", 5);
    node.sync.host.open("net").unwrap().lock().merge(w);
}

#[test]
fn delay_is_every_period_plus_up_to_a_quarter() {
    assert_eq!(resync_delay(0), Duration::from_secs(120));
    assert_eq!(resync_delay(u32::MAX), Duration::from_secs(150));
}

#[tokio::test(start_paused = true)]
async fn timer_brings_entry_the_broadcast_missed() {
    // given: neighbors; the larger node holds an entry nobody broadcast → when: the period passes → then: the smaller one has it
    let net = MemNet::new();
    let (low, high) = neighbors(&net).await;
    let author = if pid(SEED_A) == pid_of(&high) {
        SEED_A
    } else {
        SEED_B
    };
    quiet_entry(&high, author, b"k/");
    let rl = net_replica(&low).await;
    assert!(must_finish(rl.scan(b"k/")).await.unwrap().is_empty());
    let mut events = rl.subscribe();
    sleep(secs(160)).await;
    next_event(&mut events, "RemoteChange", is_remote).await;
    assert_eq!(must_finish(rl.scan(b"k/")).await.unwrap().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn only_smaller_peer_starts_reconciliation() {
    // given: neighbors → when: the larger node runs its periodic step → then: it starts no session, the smaller one does
    let net = MemNet::new();
    let (low, high) = neighbors(&net).await;
    let (rl, rh) = (
        low.sync.host.open("net").unwrap(),
        high.sync.host.open("net").unwrap(),
    );
    let mut high_events = net_replica(&high).await.subscribe();
    let mut low_events = net_replica(&low).await.subscribe();
    rh.resync_smaller();
    sleep(secs(1)).await;
    assert!(synced_now(&mut high_events).is_none());
    assert!(synced_now(&mut low_events).is_none());
    rl.resync_smaller();
    sleep(secs(1)).await;
    assert_eq!(synced_now(&mut low_events), Some(rh.me()));
}

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

/// The peer of the first `Synced` event that is in the queue.
fn synced_now(events: &mut Events) -> Option<PeerId> {
    while let Ok(event) = events.try_recv() {
        if let ReplicaEvent::Synced { peer, .. } = event {
            return Some(peer);
        }
    }
    None
}

/// A topic with the wait of `radio_on` in the hands of the test.
struct Gate {
    events: broadcast::Sender<SwarmEvent>,
    open: watch::Sender<bool>,
}

impl Membership for Gate {
    fn join(&self, _peers: &[PeerId]) -> BoxFuture<'_, NetResult<()>> {
        Box::pin(async { Ok(()) })
    }
    fn broadcast(&self, _msg: Bytes) -> BoxFuture<'_, NetResult<()>> {
        Box::pin(async { Ok(()) })
    }
    fn subscribe(&self) -> broadcast::Receiver<SwarmEvent> {
        self.events.subscribe()
    }
    fn radio_on(&self, _peer: PeerId) -> BoxFuture<'_, ()> {
        let mut open = self.open.subscribe();
        Box::pin(async move {
            let _ = open.wait_for(|on| *on).await;
        })
    }
}

/// The smaller node with a neighbor behind a closed gate, and the events of its replica.
struct Gated {
    low: Arc<MeshReplica>,
    high: PeerId,
    gate: Arc<Gate>,
    events: Events,
    _nodes: (MeshNode, MeshNode),
}

async fn gated() -> Gated {
    let net = MemNet::new();
    let (a, b) = (
        mesh_node(&net, SEED_A, NETWORK, None).await,
        mesh_node(&net, SEED_B, NETWORK, None).await,
    );
    introduce(&a, &b);
    let (low, high) = match pid(SEED_A).as_bytes() < pid(SEED_B).as_bytes() {
        true => (a, b),
        false => (b, a),
    };
    let replica = low.sync.host.open("net").unwrap();
    let gate = Arc::new(Gate {
        events: broadcast::Sender::new(1),
        open: watch::Sender::new(false),
    });
    let membership: Arc<dyn Membership> = gate.clone();
    assert!(replica.net.topic_membership.set(membership).is_ok());
    let high_id = pid_of(&high);
    replica.set_neighbor(high_id, true);
    let events = replica.events.subscribe();
    Gated {
        low: replica,
        high: high_id,
        gate,
        events,
        _nodes: (low, high),
    }
}

#[tokio::test(start_paused = true)]
async fn resync_with_an_idle_node_starts_after_its_frame() {
    let mut t = gated().await;
    t.low.resync_smaller();
    sleep(secs(1)).await;
    assert!(synced_now(&mut t.events).is_none());
    t.gate.open.send_replace(true);
    sleep(secs(1)).await;
    assert_eq!(synced_now(&mut t.events), Some(t.high));
}

#[tokio::test(start_paused = true)]
async fn sync_with_works_while_resync_waits() {
    let mut t = gated().await;
    t.low.resync_smaller();
    sleep(secs(1)).await;
    must_finish(t.low.sync_with(t.high)).await.unwrap();
    sleep(secs(1)).await;
    assert_eq!(synced_now(&mut t.events), Some(t.high));
}

#[tokio::test(start_paused = true)]
async fn waiting_resync_is_dropped_when_the_neighbor_left() {
    let mut t = gated().await;
    t.low.resync_smaller();
    sleep(secs(1)).await;
    t.low.set_neighbor(t.high, false);
    t.gate.open.send_replace(true);
    sleep(secs(1)).await;
    assert!(synced_now(&mut t.events).is_none());
}

#[tokio::test(start_paused = true)]
async fn resync_waits_for_the_beat_in_idle_mode() {
    // given: an idle node; the beat starts now and comes every 20 s
    idle::process().set(true);
    let start = Instant::now();
    let net = MemNet::new();
    let (low, _high) = neighbors(&net).await;
    let mut events = net_replica(&low).await.subscribe();
    // when: the period passes
    while synced_now(&mut events).is_none() {
        sleep(Duration::from_millis(100)).await;
    }
    // then: the session starts on a beat
    let late = start.elapsed().as_millis() % 20_000;
    assert!(late <= 200, "{late} ms after a beat");
    idle::process().set(false);
}
