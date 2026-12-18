//! The tally of an administered network: roles, exclusions and the closing of the network.
//!
//! What it does: declares the modules of the managed tally.
//! What it doesn't do: holds no logic.
//!
//! - `closure` — repeats the pass until the pinned exclusions stop growing
//! - `events` — the records of an administered network as one ordered timeline
//! - `roles` — one pass over the timeline: members, admins, exclusions, closing

mod closure;
mod events;
mod roles;

pub use closure::tally;

#[cfg(test)]
#[path = "support_tests.rs"]
mod support;
