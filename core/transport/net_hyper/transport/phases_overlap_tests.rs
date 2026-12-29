//! The overlap of the two phases: after `RELAY_DELAY` the relay phase runs beside the direct one. The clock is
//! paused.

use super::*;
use crate::transport::net_hyper::transport::slots::DialSlots;
use crate::transport::net_hyper::transport::{RELAY_LIMIT, SLOW_PUNCH_LIMIT};
use std::sync::{Arc, Mutex};
use tokio::time::{sleep, Instant};
use townjump_dht::HolepunchInfo;

const UNKNOWN: u64 = 0;
const RANDOM: u64 = 3;
const CONSISTENT: u64 = 2;

type Log = Arc<Mutex<Vec<(&'static str, u64)>>>;
type Attempt = BoxFuture<'static, NetResult<u32>>;

/// Writes the name of an event with the milliseconds since `started`.
#[derive(Clone)]
struct Events {
    log: Log,
    started: Instant,
}

impl Events {
    fn new() -> Self {
        let log = Log::default();
        let started = Instant::now();
        Events { log, started }
    }

    fn note(&self, name: &'static str) {
        let at = self.started.elapsed().as_millis() as u64;
        self.log.lock().unwrap().push((name, at));
    }

    fn seen(&self) -> Vec<(&'static str, u64)> {
        self.log.lock().unwrap().clone()
    }

    /// Notes `name` when the guard is dropped.
    fn on_drop(&self, name: &'static str) -> Guard {
        Guard(self.clone(), name)
    }
}

struct Guard(Events, &'static str);

impl Drop for Guard {
    fn drop(&mut self) {
        self.0.note(self.1);
    }
}

/// A phase that notes its first poll and its drop, and gives `out` after `after` milliseconds
/// (`None`: never).
fn phase(
    events: &Events,
    start: &'static str,
    dropped: &'static str,
    after: Option<(u64, NetResult<u32>)>,
) -> Attempt {
    let events = events.clone();
    Box::pin(async move {
        events.note(start);
        let _guard = events.on_drop(dropped);
        match after {
            Some((ms, out)) => {
                sleep(Duration::from_millis(ms)).await;
                out
            }
            None => std::future::pending().await,
        }
    })
}

fn direct(events: &Events, after: Option<(u64, NetResult<u32>)>) -> Option<Attempt> {
    Some(phase(events, "direct", "direct dropped", after))
}

fn relay(events: &Events, after: Option<(u64, NetResult<u32>)>) -> Option<Attempt> {
    Some(phase(events, "relay", "relay dropped", after))
}

async fn dial(direct: Option<Attempt>, relay: Option<Attempt>) -> (NetResult<(u32, Phase)>, u64) {
    let started = Instant::now();
    let res = direct_then_relay(direct, DIRECT_LIMIT, relay, RELAY_LIMIT).await;
    (res, started.elapsed().as_millis() as u64)
}

fn text(res: NetResult<(u32, Phase)>) -> String {
    res.expect_err("both fail").to_string()
}

#[tokio::test(start_paused = true)]
async fn relay_starts_after_the_delay() {
    let events = Events::new();
    let (res, took) = dial(direct(&events, None), relay(&events, Some((0, Ok(9))))).await;
    assert!(matches!(res, Ok((9, Phase::Relay))), "got {res:?}");
    assert_eq!(took, 2000);
    assert_eq!(events.seen()[..2], [("direct", 0), ("relay", 2000)]);
}

#[tokio::test(start_paused = true)]
async fn direct_success_before_the_delay_never_polls_the_relay() {
    let events = Events::new();
    let never: Attempt = Box::pin(async { panic!("the relay phase must not run") });
    let (res, took) = dial(direct(&events, Some((1900, Ok(7)))), Some(never)).await;
    assert!(matches!(res, Ok((7, Phase::Direct))), "got {res:?}");
    assert_eq!(took, 1900);
}

#[tokio::test(start_paused = true)]
async fn direct_wins_while_the_relay_runs() {
    let events = Events::new();
    let (res, took) = dial(direct(&events, Some((3000, Ok(7)))), relay(&events, None)).await;
    assert!(matches!(res, Ok((7, Phase::Direct))), "got {res:?}");
    assert_eq!(took, 3000);
    assert!(events.seen().contains(&("relay dropped", 3000)));
}

#[tokio::test(start_paused = true)]
async fn relay_wins_and_drops_the_direct_phase() {
    let events = Events::new();
    let (res, took) = dial(direct(&events, None), relay(&events, Some((500, Ok(9))))).await;
    assert!(matches!(res, Ok((9, Phase::Relay))), "got {res:?}");
    assert_eq!(took, 2500);
    assert!(events.seen().contains(&("direct dropped", 2500)));
}

#[tokio::test(start_paused = true)]
async fn direct_wins_a_tie() {
    let events = Events::new();
    let first = direct(&events, Some((3000, Ok(7))));
    let (res, _) = dial(first, relay(&events, Some((1000, Ok(9))))).await;
    assert!(matches!(res, Ok((7, Phase::Direct))), "got {res:?}");
}

#[tokio::test(start_paused = true)]
async fn direct_failure_during_the_overlap_waits_for_the_relay() {
    let events = Events::new();
    let first = direct(&events, Some((3000, Err(NetError::NoRoute))));
    let (res, took) = dial(first, relay(&events, Some((2000, Ok(9))))).await;
    assert!(matches!(res, Ok((9, Phase::Relay))), "got {res:?}");
    assert_eq!(took, 4000);
}

#[tokio::test(start_paused = true)]
async fn relay_failure_during_the_overlap_waits_for_the_direct_phase() {
    let events = Events::new();
    let second = relay(&events, Some((500, Err(NetError::NoRoute))));
    let (res, took) = dial(direct(&events, Some((4000, Ok(7)))), second).await;
    assert!(matches!(res, Ok((7, Phase::Direct))), "got {res:?}");
    assert_eq!(took, 4000);
}

#[tokio::test(start_paused = true)]
async fn closed_direct_phase_ends_the_overlap() {
    // before the failure of the relay phase, and after it
    for second in [None, Some((500, Err(NetError::NoRoute)))] {
        let events = Events::new();
        let first = direct(&events, Some((3000, Err(NetError::Closed))));
        let (res, took) = dial(first, relay(&events, second)).await;
        assert!(matches!(res, Err(NetError::Closed)), "got {res:?}");
        assert_eq!(took, 3000);
    }
}

#[tokio::test(start_paused = true)]
async fn both_fail_with_both_errors() {
    // (direct fails at, relay fails after, direct answered, relay answered)
    for (first_at, second_after) in [(3000, 2000), (4000, 500)] {
        for (by_direct, by_relay) in [(true, false), (false, true)] {
            let events = Events::new();
            let fail = |answered| match answered {
                true => NetError::answered("boom".into()),
                false => NetError::NoRoute,
            };
            let first = direct(&events, Some((first_at, Err(fail(by_direct)))));
            let second = relay(&events, Some((second_after, Err(fail(by_relay)))));
            let (res, _) = dial(first, second).await;
            let error = res.expect_err("both fail");
            assert!(error.member_answered(), "{by_direct} {by_relay}");
            let want = format!("{}; through a relay: {}", fail(by_direct), fail(by_relay));
            assert_eq!(error.to_string(), want);
        }
    }
}

/// A stage that has seen the member answer with `firewall` on both sides (`None`: no answer).
fn limit(time: Duration, firewall: Option<u64>) -> Limit {
    let stage = Stage::default();
    if let Some(firewall) = firewall {
        stage.filter()(&HolepunchInfo {
            remote_firewall: firewall,
            local_firewall: firewall,
            remote_addresses: Vec::new(),
            local_addresses: Vec::new(),
        });
    }
    Limit::named(time, stage)
}

fn slow_slot(limit: Limit) -> Limit {
    limit.or_slow_punch(SLOW_PUNCH_LIMIT, DialSlots::default().take_now())
}

async fn silent_dial(direct_nat: Option<u64>, relay_nat: Option<u64>) -> (String, u64) {
    let events = Events::new();
    let started = Instant::now();
    let res = direct_then_relay(
        direct(&events, None),
        limit(DIRECT_LIMIT, direct_nat),
        relay(&events, None),
        slow_slot(limit(RELAY_LIMIT, relay_nat)),
    )
    .await;
    (text(res), started.elapsed().as_millis() as u64)
}

#[tokio::test(start_paused = true)]
async fn silent_phases_end_at_the_old_limits() {
    let (_, took) = silent_dial(None, None).await;
    assert_eq!(took, 13_000);
    let (_, took) = silent_dial(None, Some(RANDOM)).await;
    assert_eq!(took, 25_000);
    let events = Events::new();
    let started = Instant::now();
    let first = direct(&events, Some((1000, Err(NetError::NoRoute))));
    let second = relay(&events, None);
    let res = direct_then_relay(first, DIRECT_LIMIT, second, RELAY_LIMIT).await;
    assert!(res.is_err());
    assert_eq!(started.elapsed(), Duration::from_secs(9));
}

#[tokio::test(start_paused = true)]
async fn slow_punch_of_the_direct_phase_ends_at_the_delay() {
    let events = Events::new();
    let res = direct_then_relay(
        direct(&events, None),
        limit(DIRECT_LIMIT, Some(RANDOM)),
        relay(&events, None),
        RELAY_LIMIT,
    )
    .await;
    assert_eq!(
        events.seen()[..3],
        [("direct", 0), ("direct dropped", 2000), ("relay", 2000)]
    );
    let error = text(res);
    assert_eq!(
        error,
        "timed out (the member answered in 0 ms, no path); through a relay: timed out"
    );
}

#[tokio::test(start_paused = true)]
async fn lasting_pair_goes_on_after_the_delay() {
    let events = Events::new();
    let res = direct_then_relay(
        direct(&events, Some((4000, Ok(7)))),
        limit(DIRECT_LIMIT, Some(CONSISTENT)),
        relay(&events, None),
        RELAY_LIMIT,
    )
    .await;
    assert!(matches!(res, Ok((7, Phase::Direct))), "got {res:?}");
    assert!(events.seen().contains(&("direct dropped", 4000)));
}

/// The direct phase that goes on starts no slow punch: its stage is told at the delay.
#[tokio::test(start_paused = true)]
async fn direct_phase_that_goes_on_leaves_the_slow_punch() {
    let book = Arc::<crate::transport::net_hyper::transport::punch_book::PunchBook>::default();
    let stage = Stage::relayed_direct(book, crate::transport::net::contract::pid(7), false);
    let filter = stage.filter();
    let late: Attempt = Box::pin(async move {
        sleep(Duration::from_secs(3)).await;
        let allowed = filter(&HolepunchInfo {
            remote_firewall: UNKNOWN,
            local_firewall: CONSISTENT,
            remote_addresses: Vec::new(),
            local_addresses: Vec::new(),
        });
        Ok(u32::from(allowed))
    });
    let events = Events::new();
    let direct_limit = Limit::named(DIRECT_LIMIT, stage);
    let res = direct_then_relay(Some(late), direct_limit, relay(&events, None), RELAY_LIMIT).await;
    assert!(matches!(res, Ok((0, Phase::Direct))), "got {res:?}");
}

#[path = "phases_handover_tests.rs"]
mod handover;
