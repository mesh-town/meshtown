//! The `hyper` transport: an adapter to townjump. Only the module list (the content is per file).
//!
//! Other modules:
//! - `accept` — parses incoming DHT connections, each in its own task
//! - `beat` — the idle mode of this node in the library
//! - `book_cap` — size cap shared by the per-peer books
//! - `conn` — A session: one control stream plus data streams; implements `PeerConn`
//! - `dht_table/` — saved table of DHT nodes: file format and periodic writer
//! - `gate` — peer admission on the server: open, or by a "peer, service" predicate
//! - `iface_hook` — binds the node's own sockets to the tunnel interface while it is up
//! - `idle_peers` — the silence limit of the streams to an idle node
//! - `keys` — node keys for townjump: one seed, one identity
//! - `link` — session counters and path information for display
//! - `netchange/` — OS network change: event source and reaction
//! - `outside_watch` — asks the node for its outside address and keeps the last one
//! - `path_watch` — reports the move of a relayed session to the direct path
//! - `records` — DHT record store over the townjump node
//! - `relay/` — relay through a network member: candidates, pick book, relay node
//! - `table` — session table: which session an incoming data stream belongs to
//! - `transport` — the `hyper` transport: DHT node, server announcement, dial by key
//! - `wire` — wire format: connection header, reply, control stream frames

pub mod accept;
mod beat;
mod book_cap;
pub mod conn;
mod dht_table;
pub mod gate;
pub mod idle_peers;
pub mod iface_hook;
pub mod keys;
pub mod link;
mod netchange;
mod outside_watch;
mod path_watch;
mod records;
mod relay;
pub mod table;
pub mod transport;
pub mod wire;

pub use relay::{RelayAdmit, RelayAdvert, RelayCandidate, RelaySource};
pub use transport::{HyperOpts, HyperTransport, KIND};

#[cfg(test)]
mod admit_tests;
#[cfg(test)]
mod contract_tests;
#[cfg(test)]
mod dead_bootstrap_tests;
#[cfg(test)]
mod probe_tests;
#[cfg(test)]
mod recv_window_tests;
#[cfg(test)]
mod relay_contract_tests;
#[cfg(test)]
pub(crate) mod test_cluster;
#[cfg(test)]
pub(crate) mod test_direct;
#[cfg(test)]
pub(crate) mod test_relay;
