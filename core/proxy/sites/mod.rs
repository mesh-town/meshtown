//! Sites a guest uses: a name that always goes to the chosen host of the name.
//!
//! What it does: keeps the list of used names per network (`registry`) and opens a connection to the host
//! of a used name (`dial`).
//! What it does not do: it does not read the settings and does not write the list (the node controller
//! does); it does not carry UDP: a datagram or a gateway frame to a used name is dropped (`gateway` — the
//! frame filter, `gateway_send` — its place before an exit, `gateway_recv` — its place before the gateway of
//! this node).
//! Links: the host side — `crate::ports_sharing::sites`; the frame — `crate::ports_sharing::frame`.

pub(crate) mod dial;
pub(crate) mod gateway;
pub(crate) mod gateway_recv;
pub(crate) mod gateway_send;
pub(crate) mod registry;

pub(crate) use dial::open_used_site;

#[cfg(test)]
mod dial_tests;
#[cfg(test)]
mod gateway_direct_tests;
#[cfg(test)]
mod gateway_exit_tests;
#[cfg(test)]
mod http_tests;
#[cfg(test)]
mod outside_exit_tests;
#[cfg(test)]
mod refusal_tests;
#[cfg(test)]
mod rig_support;
#[cfg(test)]
mod socks_tests;
#[cfg(test)]
mod udp_tests;
