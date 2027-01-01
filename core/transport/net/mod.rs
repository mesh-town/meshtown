//! Core of the network stack: types without third-party network libraries (no logic here).
//! Map: `id` — PeerId/NodeSecret; `addr` — addresses and hints; `service` — ServiceId;
//! `link` — path and network information; `error` — NetError; `replica` — record and replica trait;
//! `sync_backend` — sync (membership and replicas) and its slot; `task_label` — per-task network label.
//!
//! Path of a frame: `net/transport.rs` (traits) → `net_hyper/transport.rs` (dial and listen) →
//! `net_hyper/conn.rs` (session, control and data streams).
//!
//! Other modules:
//! - `beat_wait` — a timer that waits for the common beat while this node is idle
//! - `carrier` — builds a `PeerConn` data stream over a ready `PacketPath`
//! - `closed` — waits for a connection's `closed` flag
//! - `connect` — finds and punches a path to a node (`Connector`); the datagram path (`PacketPath`)
//! - `discovery` — discovery plugin trait: a source of node addresses
//! - `discovery_mux` — merges hints from several discovery sources, ranked per node
//! - `idle` — idle mode of this node: the switch, the beat and the keepalive timer of a link
//! - `facade/` — `NetStack` and `NetStackBuilder`; declarations only
//! - `mem/` — the substitute adapter: a network in process memory
//! - `outside_addr` — the address of this node as other nodes see it
//! - `registry` — registry of sync backends by the names in the `[net]` settings
//! - `sleep_clock` — a clock that goes on while the device is asleep
//! - `split` — `SplitTransport`: a transport made of a connector and a carrier
//! - `stream` — common async types: `BoxFuture` and the stream half pair `StreamPair`
//! - `sync` — membership of a broadcast topic: peers and events
//! - `transport` — traits `PeerConn` and `Transport`: connection to a node and a whole transport

pub mod addr;
pub(crate) mod beat_wait;
pub mod carrier;
pub(crate) mod closed;
pub mod connect;
#[cfg(test)]
pub(crate) mod contract;
pub mod discovery;
pub mod discovery_mux;
pub mod error;
pub mod facade;
pub mod id;
pub mod idle;
pub mod link;
pub mod mem;
pub(crate) mod outside_addr;
pub mod registry;
pub mod replica;
pub mod service;
pub mod sleep_clock;
pub mod split;
pub mod stream;
pub mod sync;
pub mod sync_backend;
pub mod task_label;
#[cfg(test)]
pub(crate) mod test_wait;
pub mod transport;

pub use addr::{AddrHint, PeerAddr, RelayRef};
pub use carrier::{Carrier, CarrierRole};
pub use connect::{Connector, PacketPath, PathInfo};
pub use discovery::Discovery;
pub use discovery_mux::{DiscoveryMux, HINT_TTL};
pub use error::{NetError, NetResult};
pub use facade::{CloseWith, NetStack, NetStackBuilder, ServiceGate, ServiceHandler, WeakStack};
pub use id::{IdError, NodeSecret, PeerId};
pub use link::{LinkInfo, NetInfo, PathChange, PathKind};
pub use mem::{MemConnector, MemDiscovery, MemNet};
pub use registry::{NetChoice, Registry};
pub use replica::{
    live, Replica, ReplicaEntry, ReplicaEvent, ReplicaId, SyncCount, MAX_VALUE_BYTES,
};
pub use service::{ServiceId, AUTH, EXIT, INVITE, LOG, PORT, REPLICA, SYNC};
pub use split::SplitTransport;
pub use stream::{read_to_end_limited, BoxFuture, BoxRecv, BoxSend, StreamPair};
pub use sync::{Membership, SwarmEvent};
pub use sync_backend::{Swarm, SyncBackend, SyncCtor, SyncCtx, REPLICA_DOMAINS, REPLICA_NET};
pub use transport::{NoPathWatch, PathWatch, PeerConn, Transport, NET_CHANGED, NET_LOST};
