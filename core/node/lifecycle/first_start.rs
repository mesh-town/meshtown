//! Retry of a first start whose DHT announce did not finish (a network change in the first seconds).

use crate::node::start::AnnounceFailed;

/// How many times the first start is tried again after a failed announce.
pub(super) const FIRST_START_TRIES: u32 = 3;

/// Whether a failed first start is tried again: only a failed announce, and only `FIRST_START_TRIES` times.
pub(super) fn first_start_retry(err: &anyhow::Error, tries: u32) -> bool {
    tries < FIRST_START_TRIES && err.chain().any(|c| c.is::<AnnounceFailed>())
}

#[cfg(test)]
#[path = "first_start_tests.rs"]
mod tests;
