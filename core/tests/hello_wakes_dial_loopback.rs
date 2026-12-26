//! Integration test: a `hello` that comes through another member makes a node dial its author at once.
//!
//! What it does: A, B and C are one network on the `mem` transport. The line A-C is cut and A learns the address
//! of C alone, so its retries climb to the long pause. Then the line is repaired and B links to both: the only
//! way for C to reach A is its `hello`, carried by B. A must connect to C long before the long pause ends.
//! The clock is paused, so the minutes of pauses take no real time.

use std::time::Duration;

use meshtown_core::members::network_key::NetworkKey;
use meshtown_core::node::output;
use meshtown_core::node::{self, NodeConfig};
use meshtown_core::transport::net::mem::process_net;
use tokio::time::sleep;

#[path = "common/wait.rs"]
mod wait;
use wait::{introduce, wait_until};

/// Longer than the five failures that lead to the long pause (at most 94 s), far shorter than that pause.
const UNTIL_LONG_PAUSE: Duration = Duration::from_secs(150);
/// Several `hello` periods, ending before the long pause (600 s from at least 75 s) is over.
const HELLO_LIMIT: Duration = Duration::from_secs(200);

#[tokio::test(start_paused = true)]
async fn hello_through_a_member_wakes_the_dial() {
    let key = NetworkKey::generate().unwrap();
    let a = node::start_node(NodeConfig::for_loopback_test(key.clone()))
        .await
        .unwrap();
    let b = node::start_node(NodeConfig::for_loopback_test(key.clone()))
        .await
        .unwrap();
    let c = node::start_node(NodeConfig::for_loopback_test(key))
        .await
        .unwrap();

    // given: A cannot reach C and waits for the long pause
    process_net().cut(a.id, c.id);
    let before = output::log_summary(0).last_seq;
    introduce(&a, &c).await;
    sleep(UNTIL_LONG_PAUSE).await;
    assert!(!a.members.is_member(c.id));

    // when: the line is repaired and B links to A and to C
    process_net().heal(a.id, c.id);
    introduce(&b, &a).await;
    introduce(&b, &c).await;

    // then: the hello of C, carried by B, brings A to dial C
    let linked = wait_until(HELLO_LIMIT, || a.members.is_member(c.id)).await;
    let page = output::log_page(before, 5000);
    let short_c = output::short_peer_id(&c.id);
    assert!(linked, "A did not dial C: {:?}", page.lines);
    let line = format!("{short_c}: heard through another member, redialing");
    assert!(
        page.lines.iter().any(|l| l.text.contains(&line)),
        "the dial did not come from the hello: {:?}",
        page.lines
    );

    a.shutdown().await;
    b.shutdown().await;
    c.shutdown().await;
}
