//! The wait for the VPN to come up or go down: what one look at the `tunnel` block means, as a plain function of the
//! block, the time and whether the status changed.

use std::time::Duration;

use serde_json::Value;

use crate::cli::commands::client::Node;
use crate::cli::program_name::program_name;

/// How long the VPN gets to come up or go down.
pub(super) const START_TIMEOUT: Duration = Duration::from_secs(60);

/// After the change, an error without a change of the status can be the old one: the wait goes on this long. To
/// stop, the service needs more time than to start.
const GRACE_ON: Duration = Duration::from_secs(3);
const GRACE_OFF: Duration = Duration::from_secs(12);

const POLL: Duration = Duration::from_millis(500);

/// What the command waits for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Goal {
    On,
    Off,
}

/// What one look means.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Look {
    Done,
    Keep,
    Fail(String),
    TimedOut,
}

/// The status in a `tunnel` block; a node without the block is `off`.
pub(super) fn status_of(block: &Value) -> &str {
    block["status"].as_str().unwrap_or("off")
}

/// The meaning of the block `elapsed` after the change. `changed`: the status was other than the first one at some look.
pub(super) fn look(goal: Goal, block: &Value, elapsed: Duration, changed: bool) -> Look {
    let status = status_of(block);
    let grace = match goal {
        Goal::On => GRACE_ON,
        Goal::Off => GRACE_OFF,
    };
    match (goal, status) {
        (Goal::On, "on") | (Goal::Off, "off") => Look::Done,
        (_, "error" | "needs_repair") if changed || elapsed >= grace => {
            Look::Fail(failure(goal, block))
        }
        _ if elapsed >= START_TIMEOUT => Look::TimedOut,
        _ => Look::Keep,
    }
}

/// The text of the node for a failure.
fn failure(goal: Goal, block: &Value) -> String {
    match (block["error"].as_str(), status_of(block), goal) {
        (Some(why), _, _) => format!("The VPN failed: {why}"),
        (None, "needs_repair", Goal::Off) => "The switch-off is written, but the VPN stopped and left changes that need repair. Use the repair button on the Mesh Town page.".to_string(),
        (None, "needs_repair", Goal::On) => "The VPN stopped and left changes that need repair. Use the repair button on the Mesh Town page.".to_string(),
        _ => "The VPN failed.".to_string(),
    }
}

/// The text for a wait that ran out of time.
fn timeout_text(goal: Goal) -> String {
    let word = match goal {
        Goal::On => "starting",
        Goal::Off => "stopping",
    };
    format!(
        "The VPN is still {word} after {} seconds. To see its state, run `{} vpn status`.",
        START_TIMEOUT.as_secs(),
        program_name()
    )
}

/// The `tunnel` block of the node now; an empty object when the node has none.
pub(super) fn block_of(node: &Node) -> anyhow::Result<Value> {
    let state = node.call("GET", "/api/state", None)?;
    Ok(state.get("tunnel").cloned().unwrap_or(Value::Null))
}

/// The state of one wait: the looks so far.
pub(super) struct Waiter<'a> {
    goal: Goal,
    first: &'a str,
    changed: bool,
    /// The failed requests in a row.
    failed: u32,
    /// The VPN was off at a look, and the wait looks once more.
    settled: bool,
}

impl<'a> Waiter<'a> {
    pub(super) fn new(goal: Goal, first: &'a str) -> Self {
        Waiter {
            goal,
            first,
            changed: false,
            failed: 0,
            settled: false,
        }
    }

    /// The meaning of one look: the block, or the failure of the request. One failed request does not end the
    /// wait; two in a row do. The goal `Off` is reached at the second look in a row that shows it, so an error that
    /// follows the stop is seen.
    pub(super) fn step(&mut self, seen: Result<Value, String>, elapsed: Duration) -> Look {
        let block = match seen {
            Ok(block) => block,
            Err(why) => {
                self.failed += 1;
                return if self.failed >= 2 {
                    Look::Fail(why)
                } else {
                    Look::Keep
                };
            }
        };
        self.failed = 0;
        self.changed |= status_of(&block) != self.first;
        match look(self.goal, &block, elapsed, self.changed) {
            Look::Done if self.goal == Goal::Off && !self.settled => {
                self.settled = true;
                Look::Keep
            }
            other => other,
        }
    }
}

/// Looks until the VPN reaches `goal`. `first` is the status before the change.
pub(super) async fn until(node: &Node, goal: Goal, first: &str) -> anyhow::Result<()> {
    let began = std::time::Instant::now();
    let mut waiter = Waiter::new(goal, first);
    loop {
        let seen = block_of(node).map_err(|e| e.to_string());
        match waiter.step(seen, began.elapsed()) {
            Look::Done => return Ok(()),
            Look::Fail(why) => anyhow::bail!(why),
            Look::TimedOut => anyhow::bail!(timeout_text(goal)),
            Look::Keep => tokio::time::sleep(POLL).await,
        }
    }
}

#[cfg(test)]
#[path = "wait_tests.rs"]
mod tests;
