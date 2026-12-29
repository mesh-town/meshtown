//! The handover: the filter of the direct phase refuses a slow punch, and the relay phase starts at once. The
//! clock is paused.

use super::*;
use crate::transport::net::contract::pid;
use crate::transport::net_hyper::transport::punch_book::PunchBook;

/// The limit of a direct phase whose filter refuses a random NAT, and that filter.
fn direct_limit() -> (Limit, townjump_dht::HolepunchFilter) {
    let stage = Stage::relayed_direct(Arc::<PunchBook>::default(), pid(7), false);
    let filter = stage.filter();
    (Limit::named(DIRECT_LIMIT, stage), filter)
}

fn refuse(filter: &townjump_dht::HolepunchFilter) {
    let allowed = filter(&HolepunchInfo {
        remote_firewall: RANDOM,
        local_firewall: CONSISTENT,
        remote_addresses: Vec::new(),
        local_addresses: Vec::new(),
    });
    assert!(!allowed, "the direct phase punched a random NAT");
}

/// A direct phase whose filter refuses after 300 ms, and that gives `end` that long after the refusal
/// (`None`: never).
fn handing_over(events: &Events, end: Option<(u64, NetResult<u32>)>) -> (Option<Attempt>, Limit) {
    let (limit, filter) = direct_limit();
    let log = events.clone();
    let attempt: Attempt = Box::pin(async move {
        log.note("direct");
        let _guard = log.on_drop("direct dropped");
        sleep(Duration::from_millis(300)).await;
        refuse(&filter);
        match end {
            Some((0, out)) => out,
            Some((ms, out)) => {
                sleep(Duration::from_millis(ms)).await;
                out
            }
            None => std::future::pending().await,
        }
    });
    (Some(attempt), limit)
}

async fn run(
    events: &Events,
    end: Option<(u64, NetResult<u32>)>,
    second: Option<Attempt>,
    relay_limit: Limit,
) -> (NetResult<(u32, Phase)>, u64) {
    let (first, limit_of_first) = handing_over(events, end);
    let started = Instant::now();
    let res = direct_then_relay(first, limit_of_first, second, relay_limit).await;
    (res, started.elapsed().as_millis() as u64)
}

#[tokio::test(start_paused = true)]
async fn handover_starts_the_relay_at_once() {
    let events = Events::new();
    let second = relay(&events, Some((500, Ok(9))));
    let (res, took) = run(&events, None, second, RELAY_LIMIT.into()).await;
    assert!(matches!(res, Ok((9, Phase::Relay))), "got {res:?}");
    assert_eq!(took, 800);
    assert_eq!(
        events.seen()[..2],
        [("direct", 0), ("relay", 300)],
        "the direct phase was dropped"
    );
}

#[tokio::test(start_paused = true)]
async fn known_address_wins_after_the_handover() {
    let events = Events::new();
    let second = relay(&events, None);
    let end = Some((3700, Ok(7)));
    let (res, took) = run(&events, end, second, RELAY_LIMIT.into()).await;
    assert!(matches!(res, Ok((7, Phase::Direct))), "got {res:?}");
    assert_eq!(took, 4000);
}

#[tokio::test(start_paused = true)]
async fn handover_keeps_the_limit_of_the_dial() {
    for (nat, want) in [(None, 13_000), (Some(RANDOM), 25_000)] {
        let events = Events::new();
        let relay_limit = slow_slot(limit(RELAY_LIMIT, nat));
        let (res, took) = run(&events, None, relay(&events, None), relay_limit).await;
        assert!(res.is_err());
        assert_eq!(took, want);
    }
}

#[tokio::test(start_paused = true)]
async fn handover_with_the_failure_of_the_direct_phase() {
    let events = Events::new();
    let end = Some((0, Err(NetError::NoRoute)));
    let second = relay(&events, None);
    let (res, took) = run(&events, end, second, RELAY_LIMIT.into()).await;
    assert!(res.is_err());
    assert_eq!(took, 13_000);
}

#[tokio::test(start_paused = true)]
async fn closed_direct_phase_with_the_handover_ends_the_dial() {
    let events = Events::new();
    let end = Some((0, Err(NetError::Closed)));
    let never: Attempt = Box::pin(async { panic!("the relay phase must not run") });
    let (res, took) = run(&events, end, Some(never), RELAY_LIMIT.into()).await;
    assert!(matches!(res, Err(NetError::Closed)), "got {res:?}");
    assert_eq!(took, 300);
}

#[tokio::test(start_paused = true)]
async fn success_with_the_handover_is_kept() {
    let events = Events::new();
    let never: Attempt = Box::pin(async { panic!("the relay phase must not run") });
    let end = Some((0, Ok(7)));
    let (res, _) = run(&events, end, Some(never), RELAY_LIMIT.into()).await;
    assert!(matches!(res, Ok((7, Phase::Direct))), "got {res:?}");
}

#[tokio::test(start_paused = true)]
async fn signal_before_the_first_wait_is_not_lost() {
    // given: the filter refuses before the dial waits for the sign
    let (direct_limit, filter) = direct_limit();
    refuse(&filter);
    let events = Events::new();
    // when
    let first = direct(&events, None);
    let second = relay(&events, Some((0, Ok(9))));
    let res = direct_then_relay(first, direct_limit, second, RELAY_LIMIT).await;
    // then
    assert!(matches!(res, Ok((9, Phase::Relay))), "got {res:?}");
    assert!(events.seen().contains(&("relay", 0)), "the sign was lost");
}
