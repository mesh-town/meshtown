//! Membership list ("who may be a neighbour"): record format, tally, verdict view, boot,
//! watcher and member actions.
//!
//! What it does: declares the modules of the list.
//! What it doesn't do: holds no logic.
//!
//! - `abilities` — what this node may do in its network
//! - `actions` — the member actions: exclude, admit, block, grant, leave
//! - `actions_managed` — the actions of a managed network and their refusals
//! - `authority` — the records of power: admission, grant, revocation, closing
//! - `boot` — confirms the own "admitted" records at every start
//! - `boot_plan` — the pure part of the boot: which admissions to write
//! - `deny` — why a node is not let in, and how each reason looks
//! - `floor` — the earliest time of a new record
//! - `freeze` — the format of the freeze records: the decisions of a former admin
//! - `freeze_confirm` — the freezes that the creator writes after a node lost the role
//! - `freeze_draft` — the list that the steps of the creator give, computed before the write
//! - `freeze_plan` — what a pass of the creator writes about the freezes
//! - `freeze_write` — the freeze that the creator writes before a removal
//! - `keep_removals` — keeps the removals that a node made before its admission or grant is written again
//! - `managed` — the tally of an administered network
//! - `reason_text` — cleans the note of an exclusion record before display
//! - `reasons` — the notes that admitting admins left on requests
//! - `record` — the format of the list records and their parsing
//! - `record_input` — builds the tally input from the shared list
//! - `record_io` — writes and withdraws the own list records
//! - `record_keys` — builds the keys of the list records
//! - `report` — the member list for the page: rows, statuses, refusals
//! - `runtime` — recomputes the verdicts and cuts newly denied connections
//! - `subjects` — reads the own live records of the list from a scan
//! - `tally` — the input records and the ledger of the tally
//! - `view` — the shared handle that answers "may this node be a neighbour"
//! - `view_diff` — who was newly denied and who was newly allowed
//! - `watch` — recomputes the verdicts when a replica changes or on a timer

pub mod abilities;
pub mod actions;
mod actions_managed;
pub mod authority;
pub mod boot;
mod boot_plan;
mod deny;
#[cfg(test)]
#[path = "failing_scan_support.rs"]
pub(crate) mod failing_scan;
pub mod floor;
pub mod freeze;
mod freeze_confirm;
mod freeze_draft;
mod freeze_plan;
mod freeze_write;
pub(crate) mod keep_removals;
mod managed;
pub mod reason_text;
mod reasons;
pub mod record;
mod record_input;
mod record_io;
mod record_keys;
pub mod report;
pub mod runtime;
mod subjects;
pub mod tally;
pub mod view;
mod view_diff;
pub mod watch;
#[cfg(test)]
#[path = "write_spy_support.rs"]
pub(crate) mod write_spy;
