use anyhow::{anyhow, Context};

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
