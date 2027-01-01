//! The node's own replica of entries "(author, key) → value, time, signature". Only the module wiring is here.
//!
//! - `backend` — the "mesh" sync: flooding and the `MeshReplica`
//! - `entry` — a signed entry: wire form, verification, merge order
//! - `file` — the replica file: reading, atomic writing, quarantine
//! - `host` — the host of the two replicas of the node
//! - `ids` — the replica keys: `net` and `domains`
//! - `quota` — the limits on the entries that other nodes send
//! - `replica` — the replica: in-memory state, signing, saving, events
//! - `replica_session` — the reconciliation sessions: dial and accept
//! - `replica_swarm` — the events of the broadcast topic of the replica
//! - `replica_sync` — the entry of the replica into the network: live topic and sync
//! - `saver` — saves the replica to disk, at once or after a pause
//! - `service` — accepts `REPLICA` service connections
//! - `session` — one reconciliation session over an open stream
//! - `state` — the in-memory map of entries, merging and summaries
//! - `wire` — the wire frames of reconciliation and broadcast

mod backend;
pub(crate) mod entry;
pub(crate) mod file;
mod host;
pub(crate) mod ids;
mod quota;
#[allow(clippy::module_inception)] // the file by design: `replica::MeshReplica`
mod replica;
mod replica_session;
mod replica_swarm;
mod replica_sync;
mod saver;
mod service;
pub(crate) mod session;
pub(crate) mod state;
pub(crate) mod wire;

pub use backend::{sync_ctor, MeshSync, NAME};

#[cfg(test)]
#[path = "backend_tests.rs"]
mod backend_tests;
#[cfg(test)]
#[path = "contract_tests.rs"]
mod contract_tests;
#[cfg(test)]
#[path = "replica_net_tests.rs"]
mod replica_net_tests;
#[cfg(test)]
#[path = "replica_quota_tests.rs"]
mod replica_quota_tests;
#[cfg(test)]
#[path = "replica_tests.rs"]
mod replica_tests;
#[cfg(test)]
pub(crate) mod test_support;
