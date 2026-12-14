//! The wait for the VPN to come up or go down: what one look at the `tunnel` block means, as a plain function of the
//! block, the time and whether the status changed.

use std::time::Duration;

use serde_json::Value;

use crate::cli::commands::client::Node;
use crate::cli::program_name::program_name;

/// How long the VPN gets to come up or go down.
pub(super) const START_TIMEOUT: Duration = Duration::from_secs(60);

/// After the change, an error without a change of the status can be the old one: the wait goes on this long.
const GRACE: Duration = Duration::from_secs(3);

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
    match (goal, status) {
        (Goal::On, "on") | (Goal::Off, "off") => Look::Done,
        (_, "error" | "needs_repair") if changed || elapsed >= GRACE => Look::Fail(failure(block)),
        _ if elapsed >= START_TIMEOUT => Look::TimedOut,
        _ => Look::Keep,
    }
}

/// The text of the node for a failure.
fn failure(block: &Value) -> String {
    match (block["error"].as_str(), status_of(block)) {
        (Some(why), _) => format!("The VPN failed: {why}"),
        (None, "needs_repair") => "The VPN stopped and left changes that need repair. Use the repair button on the Mesh Town page.".to_string(),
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

/// Looks until the VPN reaches `goal`. `first` is the status before the change.
pub(super) async fn until(node: &Node, goal: Goal, first: &str) -> anyhow::Result<()> {
    let began = std::time::Instant::now();
    let mut changed = false;
    loop {
        let block = block_of(node)?;
        changed |= status_of(&block) != first;
        match look(goal, &block, began.elapsed(), changed) {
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
