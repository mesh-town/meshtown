//! The process part of the settings (`ProcessSettings`): what the process host owns, not the node's network.
//! What isn't here: the network fields (`net_settings.rs`) and JSON parsing (`parse.rs`).

use super::apps_mode::AppsMode;
use super::iface_filter::IfaceFilter;
use super::settings::ListenAccess;
use super::slot_store::NetSlotId;
use crate::node::machine_memory::NODE_MEMORY_WARN_MIB_DEFAULT;

/// The fields of the `config` document that the running node does not read: SOCKS, the page, the log,
/// the memory guard, the pass-through `autostart` and the `tunnel` switch. Defaults live only in `Default`.
#[derive(Clone, Debug, PartialEq)]
pub struct ProcessSettings {
    pub socks_enabled: bool,             // socks.enabled
    pub socks_port: u16,                 // socks.port
    pub socks_access: ListenAccess,      // socks.access   — who may use the proxy
    pub socks_ifaces: IfaceFilter,       // socks.ifaces — over which networks the proxy may be used
    pub socks_strict: bool, // socks.strict — no direct fallback in the PAC when the node is down
    pub proxy_net: NetSlotId, // proxy.net — which network's exit the local proxy uses
    pub web_enabled: bool,  // web.enabled       — pass-through
    pub web_port: u16,      // web.port          — pass-through
    pub web_access: ListenAccess, // web.access      — who may open the page
    pub web_ifaces: IfaceFilter, // web.ifaces — over which networks the page may be opened
    pub log_ring_lines: u64, // log.ring_lines    — pass-through
    pub autostart_enabled: bool, // autostart.enabled — last choice from the page; the login entry in the system is the source of truth
    pub tunnel_enabled: bool, // tunnel.enabled — the user's wish; the tunnel controller makes it so
    pub tunnel_apps: Vec<String>, // tunnel.apps — the applications whose traffic goes into the mesh; kept when the mode is `all`
    pub tunnel_apps_mode: AppsMode, // tunnel.apps_mode — all applications or only the listed ones; the list is kept in both modes
    pub node_memory_warn_mib: u64, // node.memory_warn_mib — memory guard summary threshold, MiB; 0 — off
    pub node_memory_exit_mib: u64, // node.memory_exit_mib — memory guard exit threshold, MiB; 0 — off
    pub exit_max_streams: u64, // exit.max_streams — open exit streams per process; 0 = by machine memory
    pub exit_stream_window_kib: u64, // exit.stream_window_kib — unacked bytes per exit stream to the client, KiB; 0 = by machine memory
    pub node_recv_window_fixed_kib: u64, // node.recv_window_fixed_kib — fixed receive window of one stream, KiB; 0 = the node chooses it
    pub node_recv_budget_mib: u64, // node.recv_budget_mib — unread bytes of all streams together, MiB; 0 = by machine memory
    pub shadowsocks_enabled: bool, // shadowsocks.enabled
    pub shadowsocks_port: u16,     // shadowsocks.port
    pub shadowsocks_endpoint: String, // shadowsocks.endpoint — `host:port` for the phone link; empty = not set
}

impl Default for ProcessSettings {
    /// Defaults per `docs/CONFIG-FILE.md`, section 3, and `docs/WEB-API-config.md`, section 2.
    fn default() -> Self {
        ProcessSettings {
            socks_enabled: true,
            socks_port: crate::proxy::DEFAULT_SOCKS_PORT,
            socks_access: ListenAccess::Localhost,
            socks_ifaces: IfaceFilter::Auto,
            socks_strict: false,
            proxy_net: NetSlotId::main(),
            web_enabled: true,
            web_port: 7777,
            web_access: ListenAccess::Localnet,
            web_ifaces: IfaceFilter::Auto,
            log_ring_lines: 2000,
            autostart_enabled: false,
            tunnel_enabled: false,
            tunnel_apps: Vec::new(),
            tunnel_apps_mode: AppsMode::All,
            node_memory_warn_mib: NODE_MEMORY_WARN_MIB_DEFAULT,
            node_memory_exit_mib: 900,
            exit_max_streams: 0,
            exit_stream_window_kib: 0,
            node_recv_window_fixed_kib: 0,
            node_recv_budget_mib: 0,
            shadowsocks_enabled: false,
            shadowsocks_port: 8388,
            shadowsocks_endpoint: String::new(),
        }
    }
}

impl ProcessSettings {
    /// The list for the tunnel helper: empty (every application) in mode `all`, the stored list in `selected`.
    pub fn helper_apps(&self) -> Vec<String> {
        match self.tunnel_apps_mode {
            AppsMode::All => Vec::new(),
            AppsMode::Selected => self.tunnel_apps.clone(),
        }
    }

    /// `tunnel.enabled` as the controller should hear it: `selected` with an empty list turns nothing on
    /// (the `true` stays in the file), so a hand-edited file never widens the VPN to every application.
    pub fn tunnel_wish(&self) -> bool {
        self.tunnel_enabled && !self.selected_without_apps()
    }

    fn selected_without_apps(&self) -> bool {
        self.tunnel_apps_mode == AppsMode::Selected && self.tunnel_apps.is_empty()
    }
}
