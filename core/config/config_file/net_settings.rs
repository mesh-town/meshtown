//! The network part of the settings (`NetSettings`): everything the running node reads (`NodeConfig.settings`).
//! What isn't here: process fields (`process_settings.rs`) and JSON parsing (`parse.rs`).

use std::net::SocketAddr;
use std::time::Duration;

use crate::ports_sharing::sites::{Site, UsedSite};
use crate::ports_sharing::types::{Audience, Opened, Published, SharedDevice};
use crate::site_checks::geoip::Country;
use crate::transport::net::{NetChoice, PeerId};

use super::relay_mode::RelayMode;

/// The network fields of the `config` document, all filled in. Defaults live only in `Default`.
/// `Debug` is hand-written, without the network key: otherwise `{:?}` of `NodeConfig` would print it in full.
#[derive(Clone, PartialEq)]
pub struct NetSettings {
    pub network_key: Option<String>, // network.key       — only in the file
    pub node_name: Option<String>, // node.name         — the node's display name, read at start by `pick_node_name`
    pub exit_enabled: bool,        // exit.enabled
    pub exit_interface: Option<String>, // exit.interface — outgoing interface of the exit; `None` — any network
    pub exit_internal_net: Vec<String>, // exit.internal_net — sites and private ranges the exit opens; empty — off
    pub route_exits: Vec<PeerId>,       // route.exits
    pub route_country: Option<Country>, // route.country — any online exit of this country
    pub ports_published: Vec<Published>, // ports.published
    pub ports_devices: Vec<SharedDevice>, // ports.devices
    pub ports_sites: Vec<Site>,         // ports.sites
    pub ports_used_sites: Vec<UsedSite>, // ports.used_sites
    pub ports_opened: Vec<Opened>,      // ports.opened
    pub log_readers: Option<Audience>,  // log.readers — members that may read the log; `None` — off
    pub checks_enabled: bool,           // checks.enabled
    pub check_interval_sec: u64,        // checks.interval_sec
    pub doh_server: SocketAddr,         // checks.doh_server
    pub provider_dns: Option<SocketAddr>, // checks.provider_dns
    pub geo_markers: Vec<String>,       // checks.geo_markers — extra region-stub phrases, lowercase
    pub probe_interval_sec: u64,        // probe.interval_sec
    pub probe_full_cycle: bool, // probe.full_cycle — 1 MiB to all peers, not only to the exit
    pub net_choice: NetChoice,  // net.{transports,discovery,sync} — choice of the network stack
    pub relay: RelayMode,       // net.relay — relaying inside the network
}

/// A phone does not serve as an exit unless the user turns it on; every other platform does.
pub(crate) fn default_exit_enabled(android: bool) -> bool {
    !android
}

impl Default for NetSettings {
    /// Defaults per `docs/CONFIG-FILE.md`, section 3, and `docs/WEB-API-config.md`, section 2.
    fn default() -> Self {
        NetSettings {
            network_key: None,
            node_name: None,
            exit_enabled: default_exit_enabled(cfg!(any(target_os = "android", target_os = "ios"))),
            exit_interface: None,
            exit_internal_net: vec![],
            route_exits: vec![],
            route_country: None,
            ports_published: vec![],
            ports_devices: vec![],
            ports_sites: vec![],
            ports_used_sites: vec![],
            ports_opened: vec![],
            log_readers: None,
            checks_enabled: true,
            check_interval_sec: 900,
            doh_server: crate::site_checks::doh::DEFAULT_DOH,
            provider_dns: None,
            geo_markers: vec![],
            probe_interval_sec: 300,
            probe_full_cycle: false,
            net_choice: NetChoice::default(),
            relay: RelayMode::default(),
        }
    }
}

impl std::fmt::Debug for NetSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let key = self.network_key.as_ref().map(|_| "<hidden>");
        f.debug_struct("NetSettings")
            .field("network_key", &key)
            .field("node_name", &self.node_name)
            .field("exit_enabled", &self.exit_enabled)
            .field("exit_interface", &self.exit_interface)
            .field("exit_internal_net", &self.exit_internal_net)
            .field("route_exits", &self.route_exits)
            .field("route_country", &self.route_country)
            .field("ports_published", &self.ports_published)
            .field("ports_devices", &self.ports_devices)
            .field("ports_sites", &self.ports_sites)
            .field("ports_used_sites", &self.ports_used_sites)
            .field("ports_opened", &self.ports_opened)
            .field("log_readers", &self.log_readers)
            .field("checks_enabled", &self.checks_enabled)
            .field("check_interval_sec", &self.check_interval_sec)
            .field("doh_server", &self.doh_server)
            .field("provider_dns", &self.provider_dns)
            .field("geo_markers", &self.geo_markers)
            .field("probe_interval_sec", &self.probe_interval_sec)
            .field("probe_full_cycle", &self.probe_full_cycle)
            .field("net_choice", &self.net_choice)
            .field("relay", &self.relay)
            .finish()
    }
}

impl NetSettings {
    /// The bandwidth probe interval.
    pub fn probe_interval(&self) -> Duration {
        Duration::from_secs(self.probe_interval_sec)
    }

    /// The base interval of a domain check.
    pub fn check_interval(&self) -> Duration {
        Duration::from_secs(self.check_interval_sec)
    }

    /// The log list of a settings file belongs to the town key of the same file. For a node with another key
    /// the log is closed.
    pub(crate) fn log_readers_for(&self, node_key: Option<&str>) -> Option<Audience> {
        match self.network_key.as_deref() {
            Some(file_key) if Some(file_key) != node_key => None,
            _ => self.log_readers.clone(),
        }
    }
}

#[cfg(test)]
#[path = "net_settings_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "exit_iface_tests.rs"]
mod exit_iface_tests;
