//! Retry of a first start whose DHT announce did not finish (a network change in the first seconds).

use std::future::Future;

use anyhow::Result;

use crate::node::output::say;
use crate::node::start::AnnounceFailed;

/// How many times the first start is tried again after a failed announce.
pub(super) const FIRST_START_TRIES: u32 = 3;

/// Whether a failed first start is tried again: only a failed announce, and only `FIRST_START_TRIES` times.
pub(super) fn first_start_retry(err: &anyhow::Error, tries: u32) -> bool {
    tries < FIRST_START_TRIES && err.chain().any(|c| c.is::<AnnounceFailed>())
}

/// Runs `attempt` until it gives a result. Before each attempt `stop()` is asked: `true` ends with `Ok(None)`.
/// On the first start a failed announce is tried again (see `first_start_retry`): the failure is logged and
/// `on_retry` is called before the next attempt. Any other result is returned as it is.
pub(super) async fn start_with_retry<T, Fut>(
    stop: impl Fn() -> bool,
    first: bool,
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
        match attempt().await {
            Err(e) if first && first_start_retry(&e, tries) => {
                tries += 1;
                say(
                    "node",
                    format!("start failed: {e:#}; trying again ({tries} of {FIRST_START_TRIES})"),
                );
                on_retry();
            }
            other => return other,
        }
    }
}

#[cfg(test)]
#[path = "first_start_tests.rs"]
mod tests;
