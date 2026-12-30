//! The limit of a phase with a slow punch: it grows only when the member has answered in time and the phase is the
//! last one. The clock is paused.

use super::*;
use crate::transport::net_hyper::transport::slots::DialSlots;
use crate::transport::net_hyper::transport::test_phases::{
    hangs, nats, ok_noting_start, Attempt, CONSISTENT, RANDOM,
};
use crate::transport::net_hyper::transport::{CONNECT_LIMIT, RELAY_LIMIT, SLOW_PUNCH_LIMIT};
use std::sync::{Arc, Mutex};

const SECOND: Duration = Duration::from_secs(1);

/// A last phase of `time`, and an attempt whose member answers at `answer_at` seconds with a NAT of
/// kind `firewall`, then ends at `end_at` seconds (`None`: never).
fn phase(
    time: Duration,
    firewall: Option<u64>,
    answer_at: u64,
    end: Option<(u64, NetResult<u32>)>,
) -> (Attempt, Limit) {
    let stage = Stage::default();
    let filter = stage.filter();
    let attempt: Attempt = Box::pin(async move {
        let started = Instant::now();
        if let Some(firewall) = firewall {
            sleep(Duration::from_secs(answer_at)).await;
            filter(&nats(firewall, CONSISTENT));
        }
        match end {
            Some((at, out)) => {
                tokio::time::sleep_until(started + Duration::from_secs(at)).await;
                out
            }
            None => std::future::pending().await,
        }
    });
    let slot = DialSlots::default().take_now();
    let limit = Limit::named(time, stage).or_slow_punch(SLOW_PUNCH_LIMIT, slot);
    (attempt, limit)
}

async fn run(phase: (Attempt, Limit)) -> (NetResult<u32>, Duration) {
    let started = Instant::now();
    let res = limited(phase.0, phase.1).await;
    (res, started.elapsed())
}

fn timed_out(res: &NetResult<u32>) -> bool {
    matches!(res, Err(NetError::NoPath { text, .. }) if text.starts_with("timed out ("))
}

#[tokio::test(start_paused = true)]
async fn slow_punch_gets_the_long_limit() {
    let slow = phase(RELAY_LIMIT, Some(RANDOM), 1, Some((17, Ok(4))));
    let (res, took) = run(slow).await;
    assert!(matches!(res, Ok(4)), "got {res:?}");
    assert_eq!(took, 17 * SECOND);
}

#[tokio::test(start_paused = true)]
async fn slow_punch_ends_at_the_long_limit() {
    let (res, took) = run(phase(RELAY_LIMIT, Some(RANDOM), 1, None)).await;
    assert!(timed_out(&res), "got {res:?}");
    assert_eq!(took, SLOW_PUNCH_LIMIT);
}

#[tokio::test(start_paused = true)]
async fn consistent_pair_keeps_the_limit() {
    for limit in [RELAY_LIMIT, CONNECT_LIMIT] {
        let (res, took) = run(phase(limit, Some(CONSISTENT), 1, None)).await;
        assert!(timed_out(&res), "got {res:?}");
        assert_eq!(took, limit);
    }
}

#[tokio::test(start_paused = true)]
async fn silent_member_keeps_the_limit() {
    for limit in [RELAY_LIMIT, CONNECT_LIMIT] {
        let (res, took) = run(phase(limit, None, 0, None)).await;
        assert!(timed_out(&res), "got {res:?}");
        assert_eq!(took, limit);
    }
}

#[tokio::test(start_paused = true)]
async fn answer_after_the_limit_does_not_extend() {
    let (res, took) = run(phase(RELAY_LIMIT, Some(RANDOM), 9, None)).await;
    assert!(timed_out(&res), "got {res:?}");
    assert_eq!(took, RELAY_LIMIT);
}

#[tokio::test(start_paused = true)]
async fn slow_punch_of_the_direct_phase_is_not_extended() {
    // given: a slow punch in the direct phase, whose limit has no long form
    let stage = Stage::default();
    let filter = stage.filter();
    filter(&nats(RANDOM, RANDOM));
    let direct_limit = Limit::named(DIRECT_LIMIT, stage);
    let relay_start = Arc::new(Mutex::new(None));
    let started = Instant::now();
    let relay = Some(ok_noting_start(9, relay_start.clone()));
    // when
    let res = direct_then_relay(Some(hangs()), direct_limit, relay, RELAY_LIMIT).await;
    // then
    assert!(matches!(res, Ok((9, Phase::Relay))));
    let at = relay_start.lock().unwrap().expect("the relay phase ran") - started;
    assert_eq!(at, RELAY_DELAY);
}

#[tokio::test(start_paused = true)]
async fn error_ends_a_slow_punch_at_once() {
    // before the normal limit, and in the added time
    for end_at in [3, 11] {
        let failing = Some((end_at, Err(NetError::NoRoute)));
        let (res, took) = run(phase(RELAY_LIMIT, Some(RANDOM), 1, failing)).await;
        assert!(res.is_err() && !timed_out(&res), "got {res:?}");
        assert_eq!(took, Duration::from_secs(end_at));
    }
}
