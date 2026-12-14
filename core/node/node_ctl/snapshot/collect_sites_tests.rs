//! The wire "site records in the shared document -> `ports.network_sites`" through `collect()`: two real nodes
//! on loopback. The rules for the rows are in `sites_tests.rs`; here only the read of the document.

use super::*;

use std::time::Duration;

use crate::members::network_key::NetworkKey;
use crate::node::NodeConfig;
use crate::ports_sharing::{Audience, Site};
use crate::transport::net::PeerAddr;
use crate::web_gui::NetSite;

fn site(name: &str, audience: Audience) -> Site {
    Site {
        name: name.to_string(),
        ports: vec![443],
        audience,
    }
}

async fn start_pair() -> (RunningNode, RunningNode) {
    let key = NetworkKey::generate().unwrap();
    let a = crate::node::start_node(NodeConfig::for_loopback_test(key.clone()))
        .await
        .unwrap();
    let b = crate::node::start_node(NodeConfig::for_loopback_test(key))
        .await
        .unwrap();
    a.introduce(PeerAddr::new(b.id)).await;
    let both = || a.members.is_member(b.id) && b.members.is_member(a.id);
    wait_for(Duration::from_secs(20), both).await;
    (a, b)
}

async fn wait_for(limit: Duration, cond: impl Fn() -> bool) {
    let deadline = tokio::time::Instant::now() + limit;
    while !cond() && tokio::time::Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(cond(), "the nodes did not become members within {limit:?}");
}

/// The rows of `node` once they hold `count` rows, no later than 30 s after the call.
async fn rows_of(node: &RunningNode, count: usize) -> Vec<NetSite> {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(30);
    loop {
        let snap = collect(node, None, &mut DocCache::default()).await.snap;
        let rows = snap.ports.network_sites;
        if rows.len() == count || tokio::time::Instant::now() > deadline {
            return rows;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn collect_lists_the_record_of_another_member_and_not_its_own() {
    // given: A shares `stand` with everyone, B shares `mine` with everyone
    let (a, b) = start_pair().await;
    a.set_ports_sites(vec![site("stand", Audience::All)]);
    b.set_ports_sites(vec![site("mine", Audience::All)]);
    // when
    let rows = rows_of(&b, 1).await;
    // then: B sees the record of A only
    let seen: Vec<_> = rows
        .iter()
        .map(|r| (r.node.clone(), r.name.as_str()))
        .collect();
    assert_eq!(seen, vec![(a.id.to_string(), "stand")], "rows: {rows:?}");
    assert!(rows[0].shared && rows[0].online && !rows[0].used);
    assert_eq!(rows[0].ports, vec![443]);
    a.shutdown().await;
    b.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn collect_does_not_list_a_record_that_is_not_open_to_this_node() {
    // given: A shares `private` with a node that is not B, and `open` with everyone
    let (a, b) = start_pair().await;
    let stranger = crate::transport::net::NodeSecret::from_bytes(&[9; 32]).peer_id();
    a.set_ports_sites(vec![
        site("private", Audience::Nodes(vec![stranger])),
        site("open", Audience::All),
    ]);
    // when
    let rows = rows_of(&b, 1).await;
    // then
    let names: Vec<_> = rows.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, vec!["open"], "rows: {rows:?}");
    a.shutdown().await;
    b.shutdown().await;
}
