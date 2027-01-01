//! Node assembly: ties all modules into a working process.
//!
//! What it does: brings up the transports (`hyper`; `mem` in tests), the sync (swarm and domain list replica), availability
//! checks, the network stack with discovery (`invite`, `cache`, `hyperdht`) and the node's main loop (member discovery,
//! handshakes, invites, periodic status).
//! What it doesn't do: doesn't parse command-line arguments — that is `cli`.
//! Links: uses all the other library modules; `cli` calls `run_network` through `host`.
//!
//! Start here: `cli/main.rs` → `cli/commands/run/key.rs` → `host` (`host/launch.rs`) → `lifecycle::run_network`
//! → `start::start_node` → `event_loop`.
//!
//! Files:
//! - `identity` — the node identity state (`IdentityState`, `TemporaryReason`).
//! - `config` — node settings for assembly (`NodeConfig`).
//! - `running` — the running node and its live handles (`RunningNode`).
//! - `start` — assembling and starting the node (`start_node`, `bind_ephemeral`), split into start phases.
//! - `event_loop` (tasks in `event_loop_tasks.rs`) — the node's main loop: discovered addresses, member events, dial failures,
//!   retry deadlines and periodic tasks.
//! - `guard` (summary in `guard_summary.rs`) — the process memory guard: a separate OS thread measures RSS once a second, prints `[guard]` and exits before swap.
//! - `alloc` — the jemalloc allocator with a heap profile (`heap-prof` feature, Linux only) for the memory guard.
//! - `dial` — dialing a discovered member and the handshake as the initiator (`PeerDialer`).
//! - `redial` — the redial state of a not-yet-connected member, with no network (`Redial`).
//! - `lifecycle` — the "start → run → stop or restart" loops
//!   (`run`, `run_node_with_ctl`, `run_node_awaiting_key`).
//! - `fd_limit` — raises the open-files limit at process start
//! - `host` — the process host: services, page and slots for all nodes
//! - `libm_shim` — C23 float functions for soft-float ARM musl
//! - `machine_memory` — the memory size of the machine and its defaults
//! - `node_ctl` — the bridge between the node and the page
//! - `node_name` — the node name in the shared document of the network
//! - `node_state` — the exit flag and the shared value helpers in the document
//! - `output` — the node output with one timer, and the log ring
//! - `program_version` — the program version of a member, in the shared document
//! - `tcp_accept` — accepting connections from a socket that stays open after an accept error
//! - `tcp_tune` — the TCP socket tuning for the data path
//! - `telemetry` — the live state of the node in one place
//! - `wait` — bounded polling for a condition
//! - `dial_outcome` — the outcome of one dial: failure text and log lines
//! - `dial_task` — the dial task: connect and run the handshake as initiator
//! - `discovery_sources` — the discovery sources from the invite and the address cache
//! - `doc_changes` — the counters of changes to the shared document
//! - `guard_sources` — what the memory guard summary reads from live nodes
//! - `net_names` — which network stack names this binary has built in
//! - `peer_path` — records the path of a peer and watches path changes
//! - `rejoin` — calls the members into the gossip topic again when it is empty
//! - `relay_wake` — a new relay key in the shared document wakes the waiting dials

#[cfg(feature = "net-hyper")]
pub(crate) mod fd_limit;
#[cfg(feature = "net-hyper")]
pub mod host;
#[cfg(any(test, all(target_arch = "arm", target_env = "musl")))]
pub mod libm_shim;
pub(crate) mod machine_memory;
#[cfg(feature = "net-hyper")]
pub mod node_ctl;
#[cfg(feature = "net-hyper")]
pub mod node_name;
#[cfg(feature = "net-hyper")]
pub mod node_state;
#[cfg(feature = "net-hyper")]
pub mod output;
#[cfg(feature = "net-hyper")]
pub mod program_version;
#[cfg(feature = "net-hyper")]
pub(crate) mod tcp_accept;
pub mod tcp_tune;
#[cfg(feature = "net-hyper")]
pub mod telemetry;
#[cfg(feature = "net-hyper")]
pub(crate) mod wait;

#[cfg(feature = "net-hyper")]
mod alloc;
#[cfg(feature = "net-hyper")]
mod config;
#[cfg(feature = "net-hyper")]
mod dial;
#[cfg(feature = "net-hyper")]
mod dial_outcome;
#[cfg(feature = "net-hyper")]
pub(crate) mod dial_task;
#[cfg(feature = "net-hyper")]
mod discovery_sources;
#[cfg(feature = "net-hyper")]
mod doc_changes;
#[cfg(feature = "net-hyper")]
mod event_loop;
#[cfg(feature = "net-hyper")]
mod guard;
#[cfg(feature = "net-hyper")]
mod guard_sources;
#[cfg(feature = "net-hyper")]
mod identity;
#[cfg(feature = "net-hyper")]
mod lifecycle;
#[cfg(feature = "net-hyper")]
pub(crate) mod net_names;
#[cfg(feature = "net-hyper")]
mod peer_path;
#[cfg(feature = "net-hyper")]
mod redial;
#[cfg(feature = "net-hyper")]
mod rejoin;
#[cfg(feature = "net-hyper")]
mod relay_wake;
#[cfg(feature = "net-hyper")]
mod running;
#[cfg(all(test, feature = "net-hyper"))]
mod stack_tests;
#[cfg(feature = "net-hyper")]
mod start;

#[cfg(feature = "net-hyper")]
pub use config::NodeConfig;
#[cfg(feature = "net-hyper")]
pub use doc_changes::DocChanges;
#[cfg(feature = "net-hyper")]
pub use identity::{IdentityState, TemporaryReason};
#[cfg(feature = "net-hyper")]
pub use lifecycle::{run, run_network, run_node_awaiting_key, run_node_with_ctl};
#[cfg(feature = "net-hyper")]
pub use running::RunningNode;
// The proxy without a network binds its sockets to the interface of the node.
#[cfg(feature = "net-hyper")]
pub(crate) use start::iface_hook::tunnel_iface;
#[cfg(feature = "net-hyper")]
pub use start::{bind_ephemeral, start_node};
