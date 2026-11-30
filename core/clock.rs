//! Wall clock: the current time since the Unix epoch, in seconds and in microseconds.
//!
//! What it does: one place for the "now" that the rest of the library used to spell out by hand.
//! What it doesn't do: no monotonic time (use `Instant` for intervals); a clock set before the
//! epoch reads as `0`.

use std::time::{SystemTime, UNIX_EPOCH};

/// Current time in seconds since the Unix epoch; `0` with a broken clock.
pub fn unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Current time in microseconds since the Unix epoch (the scale of replica entry timestamps); `0` with a broken clock.
pub fn unix_micros() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_micros() as u64)
}

#[cfg(test)]
#[path = "clock_tests.rs"]
mod tests;
