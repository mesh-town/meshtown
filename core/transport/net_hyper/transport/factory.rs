//! DHT factory of the node: bootstrap list and the saved table.

use crate::node::machine_memory::RecvWindow;
use crate::transport::net_hyper::dht_table::{load, TTL};
use crate::transport::net_mainline::unix_now;
use std::path::Path;
use townjump_dht::DhtFactory;
use townjump_dht_peeroxide::PeeroxideFactory;

/// The DHT factory: the given bootstrap list, or the environment's defaults when there is none,
/// plus the nodes saved in `table_file`.
pub(super) fn factory_for(
    bootstrap: Option<Vec<String>>,
    table_file: Option<&Path>,
    recv_window: RecvWindow,
) -> PeeroxideFactory {
    crate::transport::net_hyper::iface_hook::install_hook();
    let mut factory = base_factory(bootstrap, recv_window);
    if let Some(path) = table_file {
        factory.set_nodes(load(path, unix_now(), TTL));
    }
    factory
}

/// The factory before the saved table is added; `recv_window` sets the receive side of the stream limits.
/// The rule that grows the window by itself runs when there is a budget. LAN discovery stays off until it is a product
/// decision; its path ignores the dial options (relay, hole punch).
fn base_factory(bootstrap: Option<Vec<String>>, recv_window: RecvWindow) -> PeeroxideFactory {
    let mut factory = match bootstrap {
        Some(list) => PeeroxideFactory {
            bootstrap: Some(list),
            ..Default::default()
        },
        None => PeeroxideFactory::from_env(),
    };
    factory.lan_discovery = false;
    factory.stream_limits = stream_limits(recv_window);
    factory
}

/// The stream limits for the receive window: the budget turns on the rule that grows the window by itself.
pub(crate) fn stream_limits(recv_window: RecvWindow) -> townjump_dht::StreamLimits {
    townjump_dht::StreamLimits {
        recv_window_max: Some(recv_window.max_bytes),
        recv_budget: recv_window.budget_bytes,
        recv_window_auto: recv_window.budget_bytes.is_some(),
        ..Default::default()
    }
}

#[cfg(test)]
#[path = "factory_tests.rs"]
mod tests;
