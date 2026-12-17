//! Journal lines of the server: one line per reason in 10 seconds, so a scan cannot flood the log.

use std::collections::HashMap;
use std::fmt::Display;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use crate::node::output::say;

const EVERY: Duration = Duration::from_secs(10);

#[derive(Default)]
pub(super) struct Throttle {
    last: Mutex<HashMap<&'static str, Instant>>,
}

impl Throttle {
    /// True when the reason has not been logged in the last 10 seconds. Records the time.
    pub fn due(&self, reason: &'static str, now: Instant) -> bool {
        let mut last = self.last.lock().unwrap_or_else(PoisonError::into_inner);
        let fresh = last
            .get(reason)
            .is_some_and(|&then| now.saturating_duration_since(then) < EVERY);
        if !fresh {
            last.insert(reason, now);
        }
        !fresh
    }

    /// Log the line unless the reason was logged lately.
    pub fn say(&self, reason: &'static str, text: impl Display) {
        if self.due(reason, Instant::now()) {
            say("shadowsocks", text);
        }
    }
}

#[cfg(test)]
#[path = "throttle_tests.rs"]
mod tests;
