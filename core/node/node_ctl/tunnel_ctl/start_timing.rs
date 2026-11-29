//! How long each phase of turning the tunnel on takes, written to the journal as one line.

use std::time::Duration;

use tokio::time::Instant;

/// The phases of one start that were reached, each with the time since the one before it. The line is printed
/// when this is dropped, so a start cut short by an error or a cancel still tells where its time went.
pub(super) struct Phases {
    done: Vec<(&'static str, Duration)>,
    last: Instant,
}

impl Phases {
    pub(super) fn new() -> Self {
        Self {
            done: Vec::new(),
            last: Instant::now(),
        }
    }

    /// Ends the phase `name`: it lasted from the previous mark (or from the creation) until now.
    pub(super) fn mark(&mut self, name: &'static str) {
        let now = Instant::now();
        self.done.push((name, now.duration_since(self.last)));
        self.last = now;
    }

    /// The journal line; empty while no phase has been marked.
    pub(super) fn line(&self) -> String {
        if self.done.is_empty() {
            return String::new();
        }
        let parts: Vec<String> = self
            .done
            .iter()
            .map(|(name, took)| format!("{name} {} ms", took.as_millis()))
            .collect();
        let total: Duration = self.done.iter().map(|(_, took)| *took).sum();
        format!(
            "start phases: {} (total {} ms)",
            parts.join(", "),
            total.as_millis()
        )
    }
}

impl Drop for Phases {
    fn drop(&mut self) {
        let line = self.line();
        if !line.is_empty() {
            crate::node::output::say("tunnel", line);
        }
    }
}
