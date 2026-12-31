//! The list that stands on an own admission or grant of a node: before the node writes such a record
//! again, it writes under its own name the records that keep the members, the admins and the
//! removals.
//!
//! - `additions` — the members and admins that the new record would take out
//! - `freezes` — the freezes of the creator that move to a copy of a removal
//! - `input` — the tally input that the plan edits, and the times of my records
//! - `plan` — the records that keep the list, found in memory
//! - `takeback` — whether the withdrawal of an own revocation is enough
//! - `write` — writes a complete plan
//!
//! What it does: `plan` finds in memory the records that keep the list: copies of the admissions,
//! grants and removals that the new record would cancel, new admissions and grants where a copy is
//! not enough, removals of the nodes that it would bring back, and the freezes of the creator that
//! name a copy. `write` writes a complete plan. `rewrite_keeping` does this and then writes the
//! record.
//! What it doesn't do: it keeps no removal that the node took back. No new record format, and no
//! change of the tally rules.

mod additions;
mod freezes;
mod input;
mod plan;
mod takeback;
mod write;

pub(super) use takeback::takeback;
pub use write::keep_list;
pub(super) use write::rewrite_keeping;
