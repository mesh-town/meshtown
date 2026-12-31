//! Network members: the key, the handshake, membership, access and synchronization.
//!
//! - `network_key` - the network key and derived subkeys.
//! - `words` - the EFF word list, the random part of the key and its check.
//! - `handshake` - the handshake on the network secret.
//! - `membership` - network members and gossip events.
//! - `service_gate` - which node may use the services of the stack.
//! - `hello` - the text of the periodic `hello` and its author.
//! - `access` - the membership list: signed admit and exclude records and the vote tally.
//! - `sync` - own synchronization: topic membership by flooding and the replica of records.
//! - `peer_names` - last known names of other members on disk.
//! - `stale_peers`, `stale_prune` - detection and removal of members that went silent.
//! - `handshake_name` — the node name that rides as a tail of the handshake
//! - `handshake_refusal` — the refusal that a responder gives at the handshake
//! - `host_label` — turns a member name into a DNS-safe address label

#[cfg(feature = "net-hyper")]
pub mod access;
#[cfg(feature = "net-hyper")]
pub mod handshake;
#[cfg(feature = "net-hyper")]
mod handshake_name;
#[cfg(feature = "net-hyper")]
mod handshake_refusal;
pub mod hello;
mod host_label;
pub use host_label::host_label;
#[cfg(feature = "net-hyper")]
pub mod membership;
#[cfg(feature = "net-hyper")]
pub mod network_key;
#[cfg(feature = "net-hyper")]
pub mod peer_names;
#[cfg(feature = "net-hyper")]
mod service_gate;
#[cfg(feature = "net-hyper")]
pub mod stale_peers;
#[cfg(feature = "net-hyper")]
pub mod stale_prune;
pub mod sync;
#[cfg(feature = "net-hyper")]
pub mod words;
