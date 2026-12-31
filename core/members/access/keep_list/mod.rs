//! The removals that stand on an own admission or grant of a node: before the node writes such a
//! record again, it writes these removals under its own name, with their old times.
//!
//! - `freezes` — the freezes of the creator that move to a copy of a removal
//! - `input` — the tally input that the plan edits, and the times of my records
//! - `plan` — the records that keep the list, found in memory
//! - `write` — writes a complete plan
//!
//! What it does: `plan` finds in memory the records that keep the list: copies of the removals that
//! the new record would cancel, removals of the nodes that it would bring back, and the freezes of
//! the creator that name a copy. `write` writes a complete plan. `rewrite_keeping` does this and
//! then writes the record.
//! What it doesn't do: it keeps no admissions and no grants of the node, and no removal that the node
//! took back. No new record format, and no change of the tally rules.

mod freezes;
mod input;
mod plan;
mod write;

pub use write::keep_list;
pub(super) use write::rewrite_keeping;
