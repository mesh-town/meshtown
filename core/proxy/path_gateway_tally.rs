//! Counts the local UDP gateway sessions so the log gets one line per window, not one per session.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::node::output::say;

const WINDOW: Duration = Duration::from_secs(60);
const FIRST_LINE: &str = "udp gateway → direct (marked)";

/// The state of the line counter: when the last line was written and how many events came after it.
#[derive(Default)]
pub(super) struct Tally {
    last_line: Option<Instant>,
    pending: u64,
}

impl Tally {
    /// Records one event. Returns the text of a line to write, or `None` inside the window.
    pub(super) fn note(&mut self, now: Instant) -> Option<String> {
        let Some(last) = self.last_line else {
            self.last_line = Some(now);
            return Some(FIRST_LINE.to_string());
        };
        self.pending += 1;
        if now.saturating_duration_since(last) < WINDOW {
            return None;
        }
        let line = format!(
            "{FIRST_LINE}: {} sessions since the last line",
            self.pending
        );
        self.last_line = Some(now);
        self.pending = 0;
        Some(line)
    }
}

static TALLY: Mutex<Tally> = Mutex::new(Tally {
    last_line: None,
    pending: 0,
});

/// Notes one direct gateway session and writes a log line when the tally asks for it.
pub(super) fn note_direct() {
    let line = match TALLY.lock() {
        Ok(mut tally) => tally.note(Instant::now()),
        Err(_) => Some(FIRST_LINE.to_string()),
    };
    if let Some(line) = line {
        say("route", &line);
    }
}

#[cfg(test)]
#[path = "path_gateway_tally_tests.rs"]
mod tests;
