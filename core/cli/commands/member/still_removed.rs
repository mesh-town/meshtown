//! `member unexclude` when the member stays removed. The command withdraws only the removal that this computer
//! made, so the removal of another admin stays.

use serde_json::Value;

use super::act::label;
use super::cmd::MemberCmd;
use crate::cli::program_name::program_name;

/// The error text when the list after `unexclude` still shows the member as removed by an admin.
pub(super) fn still_removed(cmd: &MemberCmd, after: &Value, id_full: &str) -> Option<String> {
    if !matches!(cmd, MemberCmd::Unexclude { .. }) {
        return None;
    }
    let rows = after["members"].as_array()?;
    let row = rows.iter().find(|m| m["id_full"] == id_full)?;
    let removed = row["status"] == "excluded" && row["excluded"]["how"] == "removed";
    removed.then(|| text(after, row, id_full))
}

fn text(after: &Value, row: &Value, id_full: &str) -> String {
    let id = row["id"].as_str().unwrap_or(id_full);
    format!(
        "{} is still removed from the town.{} To accept the member again, run `{} member admit {id}`.",
        label(after, id_full),
        who(after, &row["excluded"]["by"]),
        program_name()
    )
}

/// The sentence about the admin whose removal stays; empty when the list does not name another admin.
fn who(after: &Value, by: &Value) -> String {
    match by.as_str().filter(|id| after["me"] != **id) {
        Some(id) => format!(" Another admin removed it: {}.", label(after, id)),
        None => String::new(),
    }
}

#[cfg(test)]
#[path = "still_removed_tests.rs"]
mod tests;
