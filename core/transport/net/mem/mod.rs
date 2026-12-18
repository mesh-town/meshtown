//! The substitute `mem` adapter: a network in process memory (hub, path, connector, discovery, sync; carrier).
//! There is no logic here, only declarations and re-exports.
//!
//! Other modules:
//! - `carrier` — handshake over a lossless path and start of `MemConn`
//! - `conn` — `MemConn`, the `mem` connection that implements `PeerConn`
//! - `connector` — finds a slot by hint and hands out paths through the hub
//! - `discovery` — board of entries per hub and name, and the `MemDiscovery` source
//! - `frame` — connection frame: one frame per packet, first byte is the kind
//! - `hub` — the substitute network: node slots, cuts, delay, discovery boards
//! - `path` — A path: two line halves with lossless queues, delay and a close flag
//! - `replica` — in-memory replica: merge by time, live broadcast, one-off reconciliation
//! - `shared` — shared connection state: stream table, frame parsing, closing
//! - `stream` — stream halves: receive buffer, write credit, `Fin`, window return
//! - `swarm` — topic membership: nodes of one topic connect pairwise on an invite
//! - `sync` — in-memory network node: a broadcast topic and the named replicas
//! - `sync_hub` — sync hub: replicas keyed by name, network and node; weak references
//! - `tasks` — connection tasks: the writer (queue to path) and the reader (path to buffer)
//! - `transport` — `MemNet::transport`: the hub link plus the `MemCarrier` carrier

mod carrier;
pub(crate) mod conn;
mod connector;
mod discovery;
pub(crate) mod frame;
mod hub;
mod path;
mod replica;
mod shared;
mod stream;
mod swarm;
mod sync;
mod sync_hub;
mod tasks;
mod transport;

#[cfg(test)]
mod contract_tests;

/// Kind of its own hint `AddrHint::Opaque`: "mem1".
pub const MEM_HINT_KIND: u64 = 0x6d65_6d31; // "mem1"

pub use carrier::MemCarrier;
pub use connector::MemConnector;
pub use discovery::MemDiscovery;
pub use hub::{process_net, MemNet};
pub use path::{MemPath, MEM_MAX_PACKET};
pub use replica::MemReplica;
pub use swarm::MemSwarm;
pub use sync::MemSync;
pub use sync_hub::{sync_ctor, MemSyncNet};
