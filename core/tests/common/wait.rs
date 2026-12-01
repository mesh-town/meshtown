//! Polling helpers shared by the loopback scenarios, included as
//! `#[path = "common/wait.rs"] mod wait;`. Each scenario uses only part of this module: `#![allow(dead_code)]`
//! below is about the helpers kept for a neighbouring file.
#![allow(dead_code)]

use std::time::Duration;

use meshtown_core::node::RunningNode;
use meshtown_core::transport::net::{PeerAddr, PeerId};
use tokio::time::{sleep, timeout, Instant};

/// Polls the condition every 50 ms until it becomes true or `limit` expires.
pub(crate) async fn wait_until(limit: Duration, mut cond: impl FnMut() -> bool) -> bool {
    let deadline = Instant::now() + limit;
    loop {
        if cond() {
            return true;
        }
        if Instant::now() >= deadline {
            return cond();
        }
        sleep(Duration::from_millis(50)).await;
    }
}

/// `a` dials `b` (in the `mem` network the key is the whole address).
pub(crate) async fn introduce(a: &RunningNode, b: &RunningNode) {
    a.introduce(PeerAddr::new(b.id)).await;
}

/// Waits until the node recognizes the given one as a member; panics after `limit`.
pub(crate) async fn wait_member(node: &RunningNode, who: PeerId, limit: Duration) {
    let deadline = Instant::now() + limit;
    while Instant::now() < deadline {
        if node.members.is_member(who) {
            return;
        }
        sleep(Duration::from_millis(50)).await;
    }
    panic!("the handshake did not happen within {limit:?}");
}

/// Polls `cond` every 50 ms until it holds; panics with `what` after `limit`.
pub(crate) async fn eventually_within(limit: Duration, what: &str, cond: impl Fn() -> bool) {
    let wait = async {
        while !cond() {
            sleep(Duration::from_millis(50)).await;
        }
    };
    timeout(limit, wait)
        .await
        .unwrap_or_else(|_| panic!("did not happen within {limit:?}: {what}"));
}
