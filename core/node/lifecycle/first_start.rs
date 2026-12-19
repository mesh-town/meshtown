//! Retry of a start whose DHT announce did not finish (a network change in the first seconds, or no network).

use std::future::Future;
use std::time::Duration;

use anyhow::Result;

use super::start_race::STOP_POLL;
use crate::node::output::say;
use crate::node::start::AnnounceFailed;

/// How many times a start is tried again at once after a failed announce.
pub(super) const FIRST_START_TRIES: u32 = 3;

/// The pause between tries after the quick ones: the node waits for the network.
pub(super) const OFFLINE_RETRY_PAUSE: Duration = Duration::from_secs(15);

/// How long to wait before the next try of a failed start. `None`: the error is final (it is not a failed
/// announce). `ZERO`: try at once. After `FIRST_START_TRIES` quick tries the pause is `OFFLINE_RETRY_PAUSE`,
/// with no limit on the number of tries.
pub(super) fn retry_pause(err: &anyhow::Error, tries: u32) -> Option<Duration> {
    if !err.chain().any(|c| c.is::<AnnounceFailed>()) {
        return None;
    }
    match tries < FIRST_START_TRIES {
        true => Some(Duration::ZERO),
        false => Some(OFFLINE_RETRY_PAUSE),
    }
}

/// Runs `attempt` until it gives a result. Before each attempt `stop()` is asked: `true` ends with `Ok(None)`.
/// A failed announce is tried again on any cycle (see `retry_pause`): the failure is logged and `on_retry` is
/// called before the next attempt. The pause checks `stop()` every `STOP_POLL`. Any other result is returned
/// as it is.
pub(super) async fn start_with_retry<T, Fut>(
    stop: impl Fn() -> bool,
    mut on_retry: impl FnMut(),
    mut attempt: impl FnMut() -> Fut,
) -> Result<Option<T>>
where
    Fut: Future<Output = Result<Option<T>>>,
{
    let mut tries = 0u32;
    loop {
        if stop() {
            return Ok(None);
        }
        let err = match attempt().await {
            Err(e) => e,
            other => return other,
        };
        let Some(pause) = retry_pause(&err, tries) else {
            return Err(err);
        };
        tries += 1;
        log_retry(&err, tries, pause);
        on_retry();
        if wait_unless_stopped(pause, &stop).await {
            return Ok(None);
        }
    }
}

fn log_retry(err: &anyhow::Error, tries: u32, pause: Duration) {
    match pause.is_zero() {
        true => say(
            "node",
            format!("start failed: {err:#}; trying again ({tries} of {FIRST_START_TRIES})"),
        ),
        false => say(
            "node",
            format!(
                "start failed: {err:#}; trying again in {} s",
                pause.as_secs()
            ),
        ),
    }
}

/// Waits for `pause`, asking `stop()` every `STOP_POLL`. Returns `true` when a stop came first.
async fn wait_unless_stopped(pause: Duration, stop: &impl Fn() -> bool) -> bool {
    let mut left = pause;
    while !left.is_zero() {
        if stop() {
            return true;
        }
        let step = left.min(STOP_POLL);
        tokio::time::sleep(step).await;
        left -= step;
    }
    false
}

#[cfg(test)]
#[path = "first_start_tests.rs"]
mod tests;
