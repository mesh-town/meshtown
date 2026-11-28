use anyhow::{anyhow, Context, Result};

use super::*;

fn announce() -> anyhow::Error {
    anyhow!(AnnounceFailed("announce did not finish in 30 s".into()))
}

#[test]
fn announce_failure_is_retried_on_first_start() {
    for tries in 0..=2 {
        assert!(first_start_retry(&announce(), tries));
    }
}

#[test]
fn announce_failure_stops_after_three_tries() {
    assert!(!first_start_retry(&announce(), 3));
}

#[test]
fn other_first_start_error_is_final() {
    assert!(!first_start_retry(
        &anyhow!("transport hyper did not come up: x"),
        0
    ));
}

#[test]
fn wrapped_announce_failure_is_found() {
    let e = Err::<(), _>(announce()).context("boot").unwrap_err();
    assert!(first_start_retry(&e, 0));
}

use std::cell::Cell;
use std::time::Duration;

/// Runs the loop with `fails` announce failures and then `then`; returns the result, attempts and `on_retry` calls.
async fn run_loop(
    first: bool,
    fails: u32,
    stop_after: Option<u32>,
) -> (Result<Option<u32>>, u32, u32) {
    let attempts = Cell::new(0u32);
    let retries = Cell::new(0u32);
    let run = start_with_retry(
        || stop_after.is_some_and(|n| attempts.get() >= n),
        first,
        || retries.set(retries.get() + 1),
        || {
            attempts.set(attempts.get() + 1);
            let n = attempts.get();
            async move {
                match n <= fails {
                    true => Err(announce()),
                    false => Ok(Some(7)),
                }
            }
        },
    );
    let out = tokio::time::timeout(Duration::from_secs(1), run)
        .await
        .expect("the retry loop must finish");
    (out, attempts.get(), retries.get())
}

#[tokio::test]
async fn first_start_retry_loop_retries_then_gives_up() {
    let (out, attempts, retries) = run_loop(true, 2, None).await;
    assert_eq!((out.unwrap(), attempts, retries), (Some(7), 3, 2));

    let (out, attempts, retries) = run_loop(true, 99, None).await;
    assert!(out.unwrap_err().chain().any(|c| c.is::<AnnounceFailed>()));
    assert_eq!((attempts, retries), (4, 3));

    let (out, attempts, retries) = run_loop(false, 99, None).await;
    assert!(out.is_err());
    assert_eq!((attempts, retries), (1, 0));

    let (out, attempts, retries) = run_loop(true, 99, Some(1)).await;
    assert_eq!((out.unwrap(), attempts, retries), (None, 1, 1));
}
