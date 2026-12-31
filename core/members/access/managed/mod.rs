//! The tally of an administered network: roles, exclusions and the closing of the network.
//!
//! What it does: declares the modules of the managed tally.
//! What it doesn't do: holds no logic.
//!
//! - `closure` — repeats the pass until the pinned exclusions stop growing
//! - `events` — the records of an administered network as one ordered timeline
//! - `former` — the part of the standing about former admins
//! - `frozen` — which freezes of former admins are in force
//! - `roles` — one pass over the timeline: members, admins, exclusions, closing

mod closure;
mod events;
mod former;
mod frozen;
mod roles;

pub use closure::tally;

#[cfg(test)]
#[path = "support_tests.rs"]
mod support;

#[cfg(test)]
#[path = "frozen_tests.rs"]
mod frozen_tests;

#[cfg(test)]
#[path = "frozen_walk_tests.rs"]
mod frozen_walk_tests;

#[cfg(test)]
#[path = "frozen_standing_tests.rs"]
mod frozen_standing_tests;

#[cfg(test)]
#[path = "frozen_model_tests.rs"]
mod frozen_model_tests;
