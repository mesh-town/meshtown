//! `/api/state`, `/api/overview` and `/api/nets` wait for fresh snapshots after an idle page, at most about two seconds.

use std::sync::Arc;
use std::time::Duration;

use axum::http::{Method, StatusCode};
use tokio::time::Instant;

use crate::web_gui::test_host::{config_with_key, send, slot_handle, test_app, FakeHost, SnapNode};

fn router_with(age_ms: u64) -> (axum::Router, Arc<SnapNode>) {
    let (router, mut nodes) = router_with_slots(&[("main", age_ms)]);
    (router, nodes.remove(0))
}

/// A router over slots with these ids and snapshot ages.
fn router_with_slots(slots: &[(&str, u64)]) -> (axum::Router, Vec<Arc<SnapNode>>) {
    let nodes: Vec<Arc<SnapNode>> = slots
        .iter()
        .map(|_| SnapNode::new(Default::default()))
        .collect();
    let handles = slots
        .iter()
        .zip(&nodes)
        .map(|((id, age_ms), node)| {
            node.snapshot.lock().unwrap().snapshot_age_ms = *age_ms;
            slot_handle(id, node.clone(), config_with_key(None))
        })
        .collect();
    (test_app(FakeHost::new(handles)).0, nodes)
}

/// Makes the snapshot of `node` fresh after `after_ms`.
fn freshen_later(node: Arc<SnapNode>, after_ms: u64) {
    crate::node::output::spawn(async move {
        tokio::time::sleep(Duration::from_millis(after_ms)).await;
        node.snapshot.lock().unwrap().snapshot_age_ms = 0;
    });
}

#[tokio::test(start_paused = true)]
async fn state_waits_for_a_fresh_snapshot_after_idle() {
    // given: the snapshot is 6 s old and a collection lands 300 ms later
    let (router, node) = router_with(6_000);
    crate::node::output::spawn(async move {
        tokio::time::sleep(Duration::from_millis(300)).await;
        node.snapshot.lock().unwrap().snapshot_age_ms = 0;
    });
    // when: the page asks
    let (status, body) = send(&router, Method::GET, "/api/state", "").await;
    // then: the answer carries the fresh snapshot
    assert_eq!(status, StatusCode::OK, "body: {body}");
    assert_eq!(body["snapshot_age_ms"], 0);
}

#[tokio::test(start_paused = true)]
async fn state_returns_the_old_snapshot_after_two_seconds() {
    // given: the snapshot never gets fresh
    let (router, _node) = router_with(6_000);
    let started = Instant::now();
    // when: the page asks
    let (status, body) = send(&router, Method::GET, "/api/state", "").await;
    // then: the old snapshot comes back after about 2 s
    let waited = started.elapsed();
    assert_eq!(status, StatusCode::OK, "body: {body}");
    assert_eq!(body["snapshot_age_ms"], 6_000);
    assert!(
        waited >= Duration::from_millis(1_900) && waited <= Duration::from_millis(2_500),
        "{waited:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn overview_waits_until_every_snapshot_is_fresh() {
    // given: two slots with old snapshots; their collections land 300 ms and 600 ms later
    let (router, nodes) = router_with_slots(&[("main", 6_000), ("zz2222", 7_000)]);
    freshen_later(nodes[0].clone(), 300);
    freshen_later(nodes[1].clone(), 600);
    let started = Instant::now();
    // when: the command line asks for the overview
    let (status, body) = send(&router, Method::GET, "/api/overview", "").await;
    // then: both slots carry fresh snapshots, well before the limit
    assert_eq!(status, StatusCode::OK, "body: {body}");
    assert_eq!(body["slots"][0]["state"]["snapshot_age_ms"], 0, "{body}");
    assert_eq!(body["slots"][1]["state"]["snapshot_age_ms"], 0, "{body}");
    assert!(
        started.elapsed() < Duration::from_millis(1_000),
        "{:?}",
        started.elapsed()
    );
}

#[tokio::test(start_paused = true)]
async fn overview_returns_old_snapshots_after_two_seconds() {
    // given: one slot is fresh, the other never gets fresh
    let (router, _nodes) = router_with_slots(&[("main", 0), ("zz2222", 6_000)]);
    let started = Instant::now();
    // when: the command line asks for the overview
    let (status, body) = send(&router, Method::GET, "/api/overview", "").await;
    // then: the old snapshot comes back after about 2 s
    let waited = started.elapsed();
    assert_eq!(status, StatusCode::OK, "body: {body}");
    assert_eq!(
        body["slots"][1]["state"]["snapshot_age_ms"], 6_000,
        "{body}"
    );
    assert!(
        waited >= Duration::from_millis(1_900) && waited <= Duration::from_millis(2_500),
        "{waited:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn overview_with_fresh_snapshots_does_not_wait() {
    // given: every snapshot is fresh
    let (router, _nodes) = router_with_slots(&[("main", 0), ("zz2222", 4_000)]);
    let started = Instant::now();
    // when: the command line asks for the overview
    let (status, _) = send(&router, Method::GET, "/api/overview", "").await;
    // then: the answer comes at once
    assert_eq!(status, StatusCode::OK);
    assert!(
        started.elapsed() < Duration::from_millis(50),
        "{:?}",
        started.elapsed()
    );
}

#[tokio::test(start_paused = true)]
async fn nets_waits_for_a_fresh_snapshot_after_idle() {
    // given: the snapshot is 6 s old and a collection lands 300 ms later
    let (router, node) = router_with(6_000);
    freshen_later(node, 300);
    let started = Instant::now();
    // when: `town list` asks for the networks
    let (status, body) = send(&router, Method::GET, "/api/nets", "").await;
    // then: the answer waits for the collection, not for the limit
    let waited = started.elapsed();
    assert_eq!(status, StatusCode::OK, "body: {body}");
    assert!(
        waited >= Duration::from_millis(300) && waited < Duration::from_millis(1_000),
        "{waited:?}"
    );
}
