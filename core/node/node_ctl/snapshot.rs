//! Entry point of the folder: collecting the node snapshot. `collect` (in `collect.rs`) reads the running
//! `RunningNode` and telemetry in one pass and puts them into `Inputs`; `build` (in `build.rs`) is a
//! pure function with no network that decides everything else (member statuses, order, route by
//! domain).
//!
//! - `admission` — the rule "this computer is kept out of the network"
//! - `doc_cache` — the cache of the document parts of the snapshot
//! - `doc_parts` — reads the document parts for one snapshot, with timeouts
//! - `exit_info` — builds the `exit` part: the interface and the clients
//! - `exit_load` — the overload fields of the snapshot
//! - `peers` — builds the member list `peers[]`
//! - `ports` — the `ports` section: own publications and network ports
//! - `process` — the snapshot parts that do not read the node
//! - `route_state` — the route decision for `GET /api/state`
//! - `sites` — the `ports.network_sites` section

mod admission;
mod build;
mod collect;
mod doc_cache;
mod doc_parts;
mod exit_info;
mod exit_load;
mod peers;
mod ports;
mod process;
mod route_state;
mod sites;

pub(crate) use collect::{collect, Collected};
pub(in crate::node::node_ctl) use collect::{
    overlay_exit_interface, overlay_members, socks_of_face,
};
pub(crate) use doc_cache::DocCache;
pub(in crate::node::node_ctl) use ports::overlay_web_urls;
pub(crate) use process::link_status;
pub(in crate::node::node_ctl) use process::{overlay_process, phase_status, ProcessFacts};
pub(in crate::node::node_ctl) use sites::overlay_network_sites;
