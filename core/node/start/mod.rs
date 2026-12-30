//! Building and starting the node: `start` ties all modules into a working process (transports, sync, the network stack with
//! discovery, background tasks) and returns `RunningNode`.
//!
//! Files: `boot` (transports, name, identity) → `network` (sync, network stack, discovery) →
//! `serving` (domain list, checks, proxy configuration) → `entry` (swarm topic, main loop). The intermediate bundles (`Boot`, `Net`, `Serving`) are visible only inside `start`.
//!
//! - `access_wiring` — the membership list at start: boot run and watcher
//! - `assemble` — `start_node`: runs the phases and assembles `RunningNode`
//! - `preload` — reads the state files before the stack is built
//! - `proxy_wiring` — the proxy configuration and the published face
//! - `relay_advert` — publishes the own relay to the network
//! - `relay_candidates` — the relay candidates for a dial, from member adverts
//! - `sites` — the announcer and the checker of the own sites
//! - `stack` — builds the `NetStack`: transports, services, discovery
//! - `transports` — chooses the transports by `net.transports`
//! - `transports_hyper` — wires in the `hyper` transport
//! - `transports_mem` — the `mem` transport dialed by one key, for tests
//! - `transports_relay` — wires in the relay through network members

mod access_wiring;
mod assemble;
mod boot;
mod entry;
mod network;
#[cfg(all(test, feature = "net-hyper"))]
mod port_pool_tests;
mod preload;
mod proxy_wiring;
#[cfg(all(test, feature = "net-hyper"))]
mod relay_admit_tests;
mod relay_advert;
pub(in crate::node) mod relay_candidates;
#[cfg(all(test, feature = "net-hyper"))]
mod relay_path_tests;
mod serving;
mod sites;
mod stack;
mod transports;
mod transports_hyper;
pub(in crate::node) mod transports_mem;
mod transports_relay;

pub use assemble::start_node;
pub use transports::bind_ephemeral;
pub(crate) use transports::AnnounceFailed;
// The tunnel control reaches the outgoing interface hook through the start facade.
pub(crate) use crate::transport::net_hyper::iface_hook;

#[cfg(test)]
#[path = "sites_tests.rs"]
mod sites_tests;
