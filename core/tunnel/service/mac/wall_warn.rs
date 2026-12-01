//! Paces the warning about a failed look of the protection: the look runs every two seconds,
//! and the same text must not fill the log.

use std::time::{Duration, Instant};

/// The least time between two warnings with the same text.
const REPEAT: Duration = Duration::from_secs(60);

/// What the last warning said and when. No input or output.
#[derive(Default)]
pub(super) struct Warn {
    last: Option<(String, Instant)>,
}

impl Warn {
    pub(super) const fn new() -> Self {
        Self { last: None }
    }

    /// Whether the warning `text` is to be written at `now`: a new text at once, the same text after a minute.
    pub(super) fn pass(&mut self, text: &str, now: Instant) -> bool {
        let quiet = self
            .last
            .as_ref()
            .is_some_and(|(old, at)| old == text && now.duration_since(*at) < REPEAT);
        if !quiet {
            self.last = Some((text.to_string(), now));
        }
        !quiet
    }

    /// A good look: the next failure warns at once.
    pub(super) fn reset(&mut self) {
        self.last = None;
    }
}

#[cfg(test)]
#[path = "wall_warn_tests.rs"]
mod tests;
