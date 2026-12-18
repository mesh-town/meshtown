//! Core of signing in to the page: synchronous parts without network and without `App`.
//!
//! - `access` — the admission of a peer and of the node address
//! - `iface_gate` — the admission by receiving interface and its pure verdict
//! - `iface_kind` — the interface kind by name and the router rule
//! - `iface_nets` — the networks list for `/api/state` and the open addresses
//! - `iface_os` — reads the interfaces from the OS, cached for 2 seconds
//! - `limiter` — limits the failed sign-ins by peer IP
//! - `password` — hashes and verifies the page password
//! - `password_file` — the `web-password` file next to `web-token`
//! - `state` — the sign-in state of one process: sessions, tokens, limiter
//! - `tickets` — the temporary tokens and sessions of the page

pub(crate) mod access;
pub(crate) mod iface_gate;
pub(crate) mod iface_kind;
pub(crate) mod iface_nets;
pub(crate) mod iface_os;
pub(super) mod limiter;
pub(super) mod password;
pub(super) mod password_file;
pub(crate) mod state;
pub(crate) mod tickets;
