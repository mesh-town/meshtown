//! `direct_then_relay`: the direct phase first, the relay phase when it fails or runs out of time, and the
//! budgets of both phases. The clock is paused, so every limit is checked to the second.

use super::*;
use crate::transport::net_hyper::transport::{DIRECT_LIMIT, RELAY_LIMIT};
use std::sync::{Arc, Mutex};
use tokio::time::{sleep, Instant};

const SECOND: Duration = Duration::from_secs(1);

mod direct_succeeds {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn returns_its_value_and_never_polls_the_relay() {
        // given
        let direct = Some(ok_after(7, 1));
        let relay = Some(panics());
        // when
        let res = direct_then_relay(direct, DIRECT_LIMIT, relay, RELAY_LIMIT).await;
        // then
        assert!(matches!(res, Ok((7, Phase::Direct))));
    }

    #[tokio::test(start_paused = true)]
    async fn takes_the_time_of_the_direct_phase_only() {
        // given
        let started = Instant::now();
        // when
        let _ = direct_then_relay(
            Some(ok_after(7, 3)),
            DIRECT_LIMIT,
            Some(panics()),
            RELAY_LIMIT,
        )
        .await;
        // then
        assert_eq!(started.elapsed(), 3 * SECOND);
    }
}

mod direct_times_out {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn direct_timeout_starts_relay() {
        // given
        let relay_start = Arc::new(Mutex::new(None));
        let started = Instant::now();
        let relay = Some(ok_noting_start(9, relay_start.clone()));
        // when
        let res = direct_then_relay(Some(hangs()), DIRECT_LIMIT, relay, RELAY_LIMIT).await;
        // then
        assert!(matches!(res, Ok((9, Phase::Relay))));
        let at = relay_start.lock().unwrap().expect("the relay phase ran") - started;
        assert_eq!(
            at, DIRECT_LIMIT,
            "the relay starts when the direct limit is over"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn both_phases_hanging_end_with_both_errors_at_the_sum_of_the_limits() {
        // given
        let started = Instant::now();
        // when
        let res =
            direct_then_relay::<u32>(Some(hangs()), DIRECT_LIMIT, Some(hangs()), RELAY_LIMIT).await;
        // then
        assert!(is_other_with(
            &res,
            &["timed out; through a relay: timed out"]
        ));
        assert_eq!(started.elapsed(), DIRECT_LIMIT + RELAY_LIMIT);
    }
}

mod direct_fails_at_once {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn direct_error_starts_relay_at_once() {
        // given
        let relay_start = Arc::new(Mutex::new(None));
        let started = Instant::now();
        let relay = Some(ok_noting_start(9, relay_start.clone()));
        // when
        let res = direct_then_relay(
            Some(fails(NetError::NoRoute)),
            DIRECT_LIMIT,
            relay,
            RELAY_LIMIT,
        )
        .await;
        // then
        assert!(matches!(res, Ok((9, Phase::Relay))));
        let at = relay_start.lock().unwrap().expect("the relay phase ran") - started;
        assert_eq!(at, Duration::ZERO, "a refusal does not wait for the limit");
    }
}

mod direct_is_closed {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn closed_never_tries_relay() {
        // given
        let direct = Some(fails(NetError::Closed));
        // when
        let res = direct_then_relay(direct, DIRECT_LIMIT, Some(panics()), RELAY_LIMIT).await;
        // then
        assert!(matches!(res, Err(NetError::Closed)));
    }
}

mod relay_hangs {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn slow_relay_is_cut_and_both_errors_returned() {
        // given
        let started = Instant::now();
        let direct = Some(fails(NetError::NoRoute));
        // when
        let res = direct_then_relay::<u32>(direct, DIRECT_LIMIT, Some(hangs()), RELAY_LIMIT).await;
        // then
        assert!(
            is_other_with(
                &res,
                &["no route to the node", "through a relay: timed out"]
            ),
            "got {res:?}"
        );
        assert_eq!(started.elapsed(), RELAY_LIMIT);
    }
}

mod relay_fails {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn both_errors_are_reported() {
        // given
        let direct = Some(fails(NetError::NoRoute));
        let relay = Some(fails(NetError::Closed));
        // when
        let res = direct_then_relay::<u32>(direct, DIRECT_LIMIT, relay, RELAY_LIMIT).await;
        // then
        assert!(
            is_other_with(
                &res,
                &["no route to the node", "through a relay: connection closed"]
            ),
            "got {res:?}"
        );
    }
}

mod without_relay {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn without_relay_direct_keeps_its_limit() {
        // given: a dial without candidates runs under the old limit
        let started = Instant::now();
        let limit = 10 * SECOND;
        // when
        let res = direct_then_relay::<u32>(Some(hangs()), limit, None, RELAY_LIMIT).await;
        // then
        assert!(matches!(res, Err(NetError::Timeout)), "got {res:?}");
        assert_eq!(started.elapsed(), limit);
    }

    #[tokio::test(start_paused = true)]
    async fn direct_error_is_returned_as_it_is() {
        // given
        let direct = Some(fails(NetError::NoRoute));
        // when
        let res = direct_then_relay::<u32>(direct, DIRECT_LIMIT, None, RELAY_LIMIT).await;
        // then
        assert!(matches!(res, Err(NetError::NoRoute)), "got {res:?}");
    }
}

mod skipped_direct {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn skipped_direct_returns_relay_error() {
        // given
        let relay = Some(fails(NetError::NoRoute));
        // when
        let res = direct_then_relay::<u32>(None, DIRECT_LIMIT, relay, RELAY_LIMIT).await;
        // then
        assert!(matches!(res, Err(NetError::NoRoute)), "got {res:?}");
    }

    #[tokio::test(start_paused = true)]
    async fn returns_the_relay_value_marked_as_relay() {
        // when
        let res = direct_then_relay(None, DIRECT_LIMIT, Some(ok_after(5, 2)), RELAY_LIMIT).await;
        // then
        assert!(matches!(res, Ok((5, Phase::Relay))));
    }

    #[tokio::test(start_paused = true)]
    async fn relay_has_its_own_limit() {
        // given
        let started = Instant::now();
        // when
        let res = direct_then_relay::<u32>(None, DIRECT_LIMIT, Some(hangs()), RELAY_LIMIT).await;
        // then
        assert!(matches!(res, Err(NetError::Timeout)), "got {res:?}");
        assert_eq!(started.elapsed(), RELAY_LIMIT);
    }
}

mod no_phases {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn is_no_route() {
        // when
        let res = direct_then_relay::<u32>(None, DIRECT_LIMIT, None, RELAY_LIMIT).await;
        // then
        assert!(matches!(res, Err(NetError::NoRoute)), "got {res:?}");
    }
}

mod named_stages {
    use super::*;
    use crate::transport::net_hyper::transport::dial_stages::Stage;

    fn named(time: Duration) -> Limit {
        Limit::named(time, Stage::default())
    }

    #[tokio::test(start_paused = true)]
    async fn both_phases_name_their_stage() {
        // given
        let answered = Stage::default();
        let filter = answered.filter();
        tokio::time::advance(Duration::from_millis(12)).await;
        filter(&townjump_dht::HolepunchInfo {
            remote_firewall: 2,
            local_firewall: 2,
            remote_addresses: Vec::new(),
            local_addresses: Vec::new(),
        });
        let second = Limit::named(RELAY_LIMIT, answered);
        // when
        let res =
            direct_then_relay::<u32>(Some(hangs()), named(DIRECT_LIMIT), Some(hangs()), second)
                .await;
        // then
        let text = res.expect_err("both hang").to_string();
        assert_eq!(
            text,
            "timed out (no answer from the member); through a relay: timed out \
             (the member answered in 12 ms, no path)"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn closed_still_ends_the_dial() {
        let direct = Some(fails(NetError::Closed));
        let limit = named(DIRECT_LIMIT);
        let res = direct_then_relay(direct, limit, Some(panics()), named(RELAY_LIMIT)).await;
        assert!(matches!(res, Err(NetError::Closed)), "got {res:?}");
    }
}

mod slow_punch {
    use super::*;
    use crate::transport::net_hyper::transport::dial_stages::Stage;
    use crate::transport::net_hyper::transport::slots::DialSlots;
    use crate::transport::net_hyper::transport::{CONNECT_LIMIT, SLOW_PUNCH_LIMIT};

    const RANDOM: u64 = 3;
    const CONSISTENT: u64 = 2;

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
                filter(&townjump_dht::HolepunchInfo {
                    remote_firewall: firewall,
                    local_firewall: CONSISTENT,
                    remote_addresses: Vec::new(),
                    local_addresses: Vec::new(),
                });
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
        matches!(res, Err(NetError::Other(e)) if e.to_string().starts_with("timed out ("))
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
    async fn direct_phase_before_a_relay_is_not_extended() {
        // given: a slow punch in the direct phase, whose limit has no long form
        let stage = Stage::default();
        let filter = stage.filter();
        filter(&townjump_dht::HolepunchInfo {
            remote_firewall: RANDOM,
            local_firewall: RANDOM,
            remote_addresses: Vec::new(),
            local_addresses: Vec::new(),
        });
        let direct_limit = Limit::named(DIRECT_LIMIT, stage);
        let relay_start = Arc::new(Mutex::new(None));
        let started = Instant::now();
        let relay = Some(ok_noting_start(9, relay_start.clone()));
        // when
        let res = direct_then_relay(Some(hangs()), direct_limit, relay, RELAY_LIMIT).await;
        // then
        assert!(matches!(res, Ok((9, Phase::Relay))));
        let at = relay_start.lock().unwrap().expect("the relay phase ran") - started;
        assert_eq!(at, DIRECT_LIMIT);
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
}

mod answer_of_the_member {
    use super::*;

    /// A phase limit whose stage saw the member answer, or not.
    fn limit(answered: bool) -> Limit {
        let stage = Stage::default();
        if answered {
            stage.filter()(&townjump_dht::HolepunchInfo {
                remote_firewall: 2,
                local_firewall: 2,
                remote_addresses: Vec::new(),
                local_addresses: Vec::new(),
            });
        }
        Limit::named(SECOND, stage)
    }

    fn failing() -> Option<Attempt> {
        Some(fails(NetError::NoRoute))
    }

    #[tokio::test(start_paused = true)]
    async fn either_phase_marks_the_error_and_keeps_the_text() {
        for (direct, relay) in [(true, false), (false, true), (true, true), (false, false)] {
            let res = direct_then_relay(failing(), limit(direct), failing(), limit(relay)).await;
            let error = res.expect_err("both fail");
            assert_eq!(error.member_answered(), direct || relay, "{direct} {relay}");
            // The paused clock reads 0 ms.
            let outcome = |answered| match answered {
                true => "the member answered in 0 ms, no path",
                false => "no answer from the member",
            };
            let text = format!(
                "no route to the node ({}); through a relay: no route to the node ({})",
                outcome(direct),
                outcome(relay)
            );
            assert_eq!(error.to_string(), text);
        }
    }

    #[tokio::test(start_paused = true)]
    async fn one_phase_marks_its_error() {
        for answered in [true, false] {
            let res = limited(fails(NetError::NoRoute), limit(answered)).await;
            assert_eq!(res.expect_err("fails").member_answered(), answered);
        }
    }

    #[tokio::test(start_paused = true)]
    async fn closed_stays_closed() {
        let res = limited(fails(NetError::Closed), limit(true)).await;
        assert!(matches!(res, Err(NetError::Closed)), "got {res:?}");
    }
}

// --- setup and helpers ---

/// The result is `Other` and its text contains every fragment.
fn is_other_with<T>(res: &NetResult<T>, parts: &[&str]) -> bool {
    match res {
        Err(NetError::Other(e)) => parts.iter().all(|p| e.to_string().contains(p)),
        _ => false,
    }
}

type Attempt = BoxFuture<'static, NetResult<u32>>;

/// An attempt that succeeds with `value` after `secs` seconds.
fn ok_after(value: u32, secs: u64) -> Attempt {
    Box::pin(async move {
        sleep(Duration::from_secs(secs)).await;
        Ok(value)
    })
}

/// An attempt that fails with `err` at once.
fn fails(err: NetError) -> Attempt {
    Box::pin(async move { Err(err) })
}

/// An attempt that never finishes.
fn hangs() -> Attempt {
    Box::pin(std::future::pending())
}

/// An attempt that must never be polled.
fn panics() -> Attempt {
    async fn never_polled() -> NetResult<u32> {
        panic!("this phase must not run")
    }
    Box::pin(never_polled())
}

/// An attempt that notes when it was first polled and succeeds with `value`.
fn ok_noting_start(value: u32, at: Arc<Mutex<Option<Instant>>>) -> Attempt {
    Box::pin(async move {
        *at.lock().unwrap() = Some(Instant::now());
        Ok(value)
    })
}
