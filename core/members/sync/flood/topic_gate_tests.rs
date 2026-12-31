//! The topic and the service gate of the stack: a frame of a refused peer goes nowhere.

use super::test_support::{introduce, is_received, next, quiet, received_count, wait_ups, Rig};
use super::topic_tests::{hello, open};
use crate::transport::net::contract::{must_finish, pid, SEED_A, SEED_B, SEED_C};
use crate::transport::net::CloseWith;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

#[tokio::test]
async fn frame_of_a_refused_peer_is_dropped() {
    // given: B and C are peers of A only
    let rig = Rig::new();
    let (a, b, c) = (rig.node(SEED_A), rig.node(SEED_B), rig.node(SEED_C));
    introduce(&a, &b);
    introduce(&a, &c);
    let mut sa = open(&a, &[]).await;
    let mut sb = open(&b, &[pid(SEED_A)]).await;
    let mut sc = open(&c, &[pid(SEED_A)]).await;
    wait_ups(&mut sa.events, &[pid(SEED_B), pid(SEED_C)]).await;
    wait_ups(&mut sb.events, &[pid(SEED_A)]).await;
    wait_ups(&mut sc.events, &[pid(SEED_A)]).await;
    must_finish(sb.membership.broadcast(hello("before")))
        .await
        .expect("broadcast");
    next(&mut sa.events, is_received).await;
    next(&mut sc.events, is_received).await;
    // when: the gate of A refuses B, and the link stays open
    let refused = Arc::new(AtomicBool::new(false));
    let flag = refused.clone();
    a.stack.set_service_gate(Arc::new(move |peer, _| {
        match flag.load(Ordering::SeqCst) && peer == pid(SEED_B) {
            true => Err(CloseWith {
                code: 403,
                reason: b"test",
            }),
            false => Ok(()),
        }
    }));
    refused.store(true, Ordering::SeqCst);
    must_finish(sb.membership.broadcast(hello("after")))
        .await
        .expect("broadcast");
    // then: A does not receive it and does not forward it
    assert_eq!(received_count(&quiet(&mut sa.events).await), 0);
    assert_eq!(received_count(&quiet(&mut sc.events).await), 0);
    // and: the allowed neighbour is still heard
    must_finish(sc.membership.broadcast(hello("from c")))
        .await
        .expect("broadcast");
    next(&mut sa.events, is_received).await;
}
