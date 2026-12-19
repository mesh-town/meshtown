use anyhow::{anyhow, Context, Result};

use super::*;

fn announce() -> anyhow::Error {
    anyhow!(AnnounceFailed("announce did not finish in 30 s".into()))
}

#[test]
fn announce_failure_is_retried_at_once_three_times() {
    for tries in 0..=2 {
        assert_eq!(retry_pause(&announce(), tries), Some(Duration::ZERO));
    }
}

#[test]
fn announce_failure_after_three_tries_waits_for_the_pause() {
    for tries in [3, 50] {
        assert_eq!(retry_pause(&announce(), tries), Some(OFFLINE_RETRY_PAUSE));
    }
}

#[test]
fn other_start_error_is_final() {
    assert_eq!(
        retry_pause(&anyhow!("transport hyper did not come up: x"), 0),
        None
    );
}

#[test]
fn wrapped_announce_failure_is_found() {
    let e = Err::<(), _>(announce()).context("boot").unwrap_err();
    assert_eq!(retry_pause(&e, 0), Some(Duration::ZERO));
}

use std::cell::Cell;
use std::time::Duration;
use tokio::time::Instant;

/// Runs the loop with `fails` failures and then `Ok(Some(7))`; returns the result, attempts, `on_retry`
/// calls and the (virtual) time spent. `stop_at`: the stop request comes after that much time.
/// `other`: the failures are not announce failures.
async fn run_loop(
    fails: u32,
    stop_at: Option<Duration>,
    other: bool,
) -> (Result<Option<u32>>, u32, u32, Duration) {
    let attempts = Cell::new(0u32);
    let retries = Cell::new(0u32);
    let began = Instant::now();
    let out = start_with_retry(
        || stop_at.is_some_and(|d| began.elapsed() >= d),
        || retries.set(retries.get() + 1),
        || {
            attempts.set(attempts.get() + 1);
            let n = attempts.get();
            async move {
                match (n <= fails, other) {
                    (true, false) => Err(announce()),
                    (true, true) => Err(anyhow!("port in use")),
                    _ => Ok(Some(7)),
                }
            }
        },
    )
    .await;
    (out, attempts.get(), retries.get(), began.elapsed())
}

#[tokio::test(start_paused = true)]
async fn retry_loop_keeps_trying_until_the_start_succeeds() {
    let (out, attempts, retries, took) = run_loop(6, None, false).await;
    assert_eq!((out.unwrap(), attempts, retries), (Some(7), 7, 6));
    assert_eq!(took, OFFLINE_RETRY_PAUSE * 3);
}

#[tokio::test(start_paused = true)]
async fn retry_loop_retries_on_a_later_cycle_too() {
    let (out, attempts, retries, _) = run_loop(2, None, false).await;
    assert_eq!((out.unwrap(), attempts, retries), (Some(7), 3, 2));
}

#[tokio::test(start_paused = true)]
async fn a_stop_during_the_pause_ends_the_loop() {
    let (out, attempts, _, took) = run_loop(99, Some(Duration::from_secs(5)), false).await;
    assert_eq!((out.unwrap(), attempts), (None, 4));
    assert!(took < OFFLINE_RETRY_PAUSE, "stop took {took:?}");
}

#[tokio::test(start_paused = true)]
async fn other_error_ends_the_loop_at_once() {
    let (out, attempts, retries, _) = run_loop(99, None, true).await;
    assert!(out.is_err());
    assert_eq!((attempts, retries), (1, 0));
}
