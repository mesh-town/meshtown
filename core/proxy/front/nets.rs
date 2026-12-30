//! The directory of published proxy configurations of the running networks, shared by the listener and the seat.

use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

use crate::config::config_file::NetSlotId;
use crate::exit::PeerConnPool;
use crate::ports_sharing::sites::UsedSite;
use crate::ports_sharing::PortReach;
use crate::proxy::mesh::catalog::{addresses, devices, rows_of, Device};
use crate::proxy::mesh::host::{host_url, MESH_SUFFIX};
use crate::proxy::mesh::probe::ProbeBoard;
use crate::proxy::sites::registry::{UsedHit, UsedSites};
use crate::proxy::socks5::Target;
use crate::proxy::ProxyConfig;
use crate::transport::net::{PeerId, PORT};

/// One running network: its slot, its published configuration and its pool of connections to members for the
/// port protocol (one per network; clones share the connections).
#[derive(Clone)]
pub(crate) struct NetEntry {
    pub id: NetSlotId,
    pub cfg: ProxyConfig,
    pub ports: PeerConnPool,
}

impl NetEntry {
    fn new(id: NetSlotId, cfg: ProxyConfig) -> NetEntry {
        // The speed registry holds each connection, so a dropped one stays open for its streams.
        let ports = cfg.pool.for_service(PORT);
        NetEntry { id, cfg, ports }
    }
}

/// The mesh address of one device in one network, as written in a browser.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MeshAddress {
    pub net: NetSlotId,
    pub peer: PeerId,
    /// `<address>.meshtown`.
    pub host: String,
}

impl MeshAddress {
    /// The link to `port` of this device: port 80 is left out, port 443 selects `https`.
    pub fn url(&self, port: u16) -> String {
        host_url(&self.host, port)
    }
}

/// Published configuration of every running network; clones share the same map.
#[derive(Clone, Default)]
pub(crate) struct NetDirectory {
    map: Arc<RwLock<BTreeMap<NetSlotId, NetEntry>>>,
    probes: ProbeBoard,
    /// The names the guest uses, per network; apart from `map`, so that a stopped network keeps its names.
    used: UsedSites,
}

impl NetDirectory {
    /// The browser probe marks the proxy has seen.
    pub(crate) fn probes(&self) -> ProbeBoard {
        self.probes.clone()
    }

    pub(crate) fn put(&self, id: &NetSlotId, cfg: ProxyConfig) {
        self.map
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .insert(id.clone(), NetEntry::new(id.clone(), cfg));
    }

    /// Replaces the list of used names of a network; an empty list removes it. `put` and `remove` of the
    /// network do not touch it.
    pub(crate) fn set_used_sites(&self, id: &NetSlotId, list: &[UsedSite]) {
        self.used.set(id, list);
    }

    /// The network left the process: its list goes away and no later write of the old controller brings it back.
    pub(crate) fn leave_used_sites(&self, id: &NetSlotId) {
        self.used.leave(id);
    }

    /// Where a requested name goes, or `None` when no network uses it.
    pub(crate) fn used_site(&self, target: &Target) -> Option<UsedHit> {
        self.used.hit(target)
    }

    /// Every used name of every saved network, also of a stopped one: ascending, without repeats.
    pub(crate) fn used_names(&self) -> Vec<String> {
        self.used.names()
    }

    /// The used names of one network with the reason of the last refusal.
    pub(crate) fn used_rows(&self, id: &NetSlotId) -> Vec<crate::proxy::sites::registry::UsedRow> {
        self.used.rows(id)
    }

    /// Records the last refusal of a used name; `None` — the connection opened.
    pub(crate) fn note_used(
        &self,
        id: &NetSlotId,
        name: &str,
        host: PeerId,
        error: Option<PortReach>,
    ) {
        self.used.note(id, name, host, error);
    }

    /// The running network `id`.
    pub(crate) fn entry(&self, id: &NetSlotId) -> Option<NetEntry> {
        let map = self.map.read().unwrap_or_else(|e| e.into_inner());
        map.get(id).cloned()
    }

    pub(crate) fn remove(&self, id: &NetSlotId) {
        self.map
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .remove(id);
    }

    pub(crate) fn get(&self, id: &NetSlotId) -> Option<ProxyConfig> {
        self.map
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .get(id)
            .map(|entry| entry.cfg.clone())
    }

    /// All running networks, ascending by slot id.
    pub(crate) fn entries(&self) -> Vec<NetEntry> {
        self.map
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .values()
            .cloned()
            .collect()
    }

    /// The address of every device listed by the running networks.
    pub(crate) fn mesh_addresses(&self) -> Vec<MeshAddress> {
        let devices = devices(rows_of(&self.entries()));
        let issued = addresses(&devices);
        let host_of = |d: &Device| format!("{}.{MESH_SUFFIX}", issued[&d.peer]);
        devices
            .iter()
            .map(|d| MeshAddress {
                net: d.net.clone(),
                peer: d.peer,
                host: host_of(d),
            })
            .collect()
    }

    /// Like `entries`, but an empty directory gives one entry made of `chosen` for the main slot.
    pub(crate) fn entries_or(&self, chosen: &ProxyConfig) -> Vec<NetEntry> {
        let entries = self.entries();
        if entries.is_empty() {
            return vec![NetEntry::new(NetSlotId::main(), chosen.clone())];
        }
        entries
    }
}
