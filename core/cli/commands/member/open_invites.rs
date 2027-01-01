//! The line after `member exclude`: an invite that still works can bring the removed computer back.

use serde_json::Value;

use super::list::clean;
use crate::cli::commands::client::Node;

/// How many notes the line names before "and N more".
const NAMED_MAX: usize = 3;

/// Reads the open invites and writes the line to stderr. A failed read does not fail the command.
pub(super) fn warn(node: &Node, member: &str) {
    let line = match node.call("GET", &node.net_path("network/invites"), None) {
        Ok(reply) => open_line(&reply, member),
        Err(e) => Some(failed_line(&e.to_string(), member)),
    };
    if let Some(line) = line {
        eprintln!("{line}");
    }
}

/// The line for the reply of `GET network/invites`; none when no invite works.
fn open_line(reply: &Value, member: &str) -> Option<String> {
    let invites = reply["invites"].as_array().filter(|a| !a.is_empty())?;
    Some(format!(
        "{} {member} can come back with a pending invite. Revoke the invites that {member} may have: open the Mesh Town page, the Members tab, \"Pending invites\".",
        count_text(invites)
    ))
}

fn count_text(invites: &[Value]) -> String {
    let head = match invites.len() {
        1 => "One pending invite still works".to_string(),
        n => format!("{n} pending invites still work"),
    };
    match notes_text(invites) {
        Some(notes) => format!("{head}: {notes}."),
        None => format!("{head}."),
    }
}

/// Up to three notes in quotes; "and N more" counts all the other invites.
fn notes_text(invites: &[Value]) -> Option<String> {
    let named: Vec<String> = invites
        .iter()
        .filter_map(|i| i["for_whom"].as_str())
        .filter(|note| !note.is_empty())
        .take(NAMED_MAX)
        .map(|note| format!("\"{}\"", clean(note)))
        .collect();
    let rest = invites.len() - named.len();
    match (named.is_empty(), rest) {
        (true, _) => None,
        (false, 0) => Some(named.join(", ")),
        (false, _) => Some(format!("{} and {rest} more", named.join(", "))),
    }
}

fn failed_line(error: &str, member: &str) -> String {
    format!(
        "Mesh Town could not read the pending invites: {}. {member} can come back with a pending invite. Look at \"Pending invites\" on the Members tab of the Mesh Town page.",
        error.trim_end_matches('.')
    )
}

#[cfg(test)]
#[path = "open_invites_tests.rs"]
mod tests;
