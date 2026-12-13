//! The exit's internal network list: sites and private address ranges an exit user may reach.
//!
//! Files: `entry` — parsing, normalizing and matching of list entries; `shared` — the list shared between the
//! exit and the live setting, and the system DNS lookup; `check` — private addresses of listed sites that no
//! range of the list covers.

mod check;
mod entry;
mod shared;

#[cfg(test)]
pub(in crate::exit) mod scripted;

pub(crate) use entry::{normalize_entry, InternalList};
pub(crate) use shared::system_lookup;
pub use shared::InternalNet;
