//! Which applications go into the mesh: the list from the node's settings, the owner of a new connection and the
//! routing decision that follows from the two.
//!
//! What it does: the pure match of an executable path against the list (`matching`), the decision per session
//! (`route`), and, on Windows and macOS, the owner of a connection from the system's connection tables or process
//! tables (`owner`).
//! What it does not do: it does not touch the network; elsewhere the owner is never known and the list is not
//! consulted (everything goes into the mesh, as without a list).
//!
//! Other modules:
//! - `installed` — installed applications for the app picker

mod installed;
mod matching;
pub(crate) mod owner;
mod route;

pub(crate) use installed::{default_roots, installed_apps};
pub(crate) use matching::AppList;
pub(crate) use route::{
    live, load, replace, snapshot, unmet, AppRouter, LiveList, Met, OwnerLookup,
};

#[cfg(test)]
#[path = "installed_tests.rs"]
mod installed_tests;
#[cfg(test)]
#[path = "match_tests.rs"]
mod match_tests;
#[cfg(test)]
#[path = "route_tests.rs"]
mod route_tests;
