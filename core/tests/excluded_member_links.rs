//! An excluded member loses every link to the network at once, and a member that leaves still tells the others.
//! Real nodes over the in-process network with the list consulted (`open_list = false`).

#[path = "common/invite_nodes.rs"]
mod common;
#[path = "common/managed_net.rs"]
mod managed;
#[path = "common/invite_mesh.rs"]
mod mesh;

use std::sync::atomic::Ordering;
use std::time::Duration;

use common::{introduce, wait_member};
use managed::{wait_records_travel, ManagedNet};
use meshtown_core::members::access::actions::{apply, MemberAction};
use meshtown_core::members::access::record::{ensure, AclKind, AclValue, Via};
use meshtown_core::members::access::tally::How;
use meshtown_core::node::RunningNode;
use meshtown_core::transport::net::{PeerId, REPLICA, SYNC};
use meshtown_core::transport::net_mainline::unix_now;
use tokio::time::{sleep, timeout};

/// The external deadline of one wait.
const LIMIT: Duration = Duration::from_secs(15);
/// How long a record that must not arrive is given to (wrongly) arrive.
const SETTLE: Duration = Duration::from_secs(3);

/// The creator and an admitted member, both members of each other.
async fn pair(net: &ManagedNet) -> (RunningNode, RunningNode) {
    let a = net.start_root(net.base.clone()).await;
    let b = net.start_member(32, Vec::new()).await;
    let value = AclValue {
        kind: AclKind::Admit,
        subject: b.id,
        via: Via::None,
        made_unix: unix_now(),
        note: String::new(),
    };
    ensure(a.domains.shared_replica().as_ref(), &value)
        .await
        .unwrap();
    a.access.refresh().await.unwrap();
    introduce(&a, &b).await;
    wait_member(&a, b.id, LIMIT).await;
    wait_member(&b, a.id, LIMIT).await;
    wait_records_travel(&a, &b).await;
    (a, b)
}

async fn write(node: &RunningNode, key: &str) {
    let replica = node.domains.shared_replica();
    replica
        .set_own(key.as_bytes(), "v".into())
        .await
        .expect("write");
}

async fn has(node: &RunningNode, author: PeerId, key: &str) -> bool {
    let replica = node.domains.shared_replica();
    let got = replica.get(author, key.as_bytes()).await.expect("read");
    got.is_some()
}

async fn arrives(node: &RunningNode, author: PeerId, key: &str) {
    let wait = async {
        while !has(node, author, key).await {
            sleep(Duration::from_millis(50)).await;
        }
    };
    assert!(
        timeout(LIMIT, wait).await.is_ok(),
        "record {key:?} did not arrive"
    );
}

async fn act(a: &RunningNode, action: MemberAction) {
    let changed = timeout(LIMIT, apply(&a.access, action))
        .await
        .expect("the action in time");
    assert_eq!(changed, Ok(true));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn excluded_member_loses_sync_link() {
    // given: records travel both ways between a and b
    let net = ManagedNet::new();
    let (a, b) = pair(&net).await;
    write(&a, "test/a-before").await;
    write(&b, "test/b-before").await;
    arrives(&b, a.id, "test/a-before").await;
    arrives(&a, b.id, "test/b-before").await;
    let neighbors = || a.gossip_neighbor_count.load(Ordering::Relaxed);
    assert!(
        common::wait_until(LIMIT, || neighbors() == 1).await,
        "b is not a neighbor of a"
    );
    // when: a excludes b
    act(&a, MemberAction::Exclude(b.id, None)).await;
    // then: the broadcast loses b
    assert!(
        common::wait_until(LIMIT, || neighbors() == 0).await,
        "b stayed a neighbor of a"
    );
    assert!(!a.stack.lets(b.id, SYNC) && !a.stack.lets(b.id, REPLICA));
    // and: no record goes either way, although b asks for a reconciliation itself
    write(&a, "test/a-after").await;
    write(&b, "test/b-after").await;
    let _ = timeout(LIMIT, b.domains.sync_shared_with(a.id)).await;
    sleep(SETTLE).await;
    assert!(!has(&b, a.id, "test/a-after").await, "b read from a");
    assert!(!has(&a, b.id, "test/b-after").await, "a took from b");
    a.shutdown().await;
    b.shutdown().await;
}

fn left_for(a: &RunningNode, who: PeerId) -> bool {
    let v = a.members.access().verdicts().expect("published");
    v.ledger.how_excluded(&who) == Some(How::Left)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_node_that_leaves_still_tells_the_others() {
    let net = ManagedNet::new();
    let (a, b) = pair(&net).await;
    act(&b, MemberAction::Leave).await;
    assert!(
        common::wait_until(LIMIT, || left_for(&a, b.id)).await,
        "a did not learn that b left"
    );
    a.shutdown().await;
    b.shutdown().await;
}
