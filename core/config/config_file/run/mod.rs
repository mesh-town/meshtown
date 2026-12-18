//! Prepares the node start from the settings file and flags (`prepare`): assembles everything for the start.
//! (`docs/CONFIG-FILE.md`, section 5). Not here: parsing and writing the file as such (`parse.rs`,
//! `save.rs`) — this module decides whether to read/write, and prints the outcome to the log.
//!
//! Split by file: `prepare` is the entry (`RunConfig`, `prepare`, `PrepareOutcome`);
//! `helpers` — small shared functions; `sources` — the three file sources other than a parsed one
//! (`Disabled`/`Nowhere`/`Absent`/broken); `parsed` — the file parsed, a rewrite when data is
//! lost; `journal` — what to say in the log after the outcome.
//!
//! - `fresh` — creates a settings file from scratch on the first start

mod fresh;
mod helpers;
mod journal;
mod parsed;
mod prepare;
mod sources;

pub use fresh::{create_fresh, Fresh};
pub(super) use helpers::keep_copy_before_lossy_write;
pub use helpers::new_secret;
pub use prepare::{prepare, RunConfig};
