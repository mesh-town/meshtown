//! The `FIELDS` table: 48 stored paths and 6 computed ones (mode `ReadOnly`, no field in `Settings`).
//! Row order is the file output order (`render.rs`); computed rows sit in their own section.

use crate::node::net_names;

use super::super::apps_mode::AppsMode;
use super::super::settings::ListenAccess;
use super::kinds_devices::DevicesList;
use super::kinds_ifaces::{ExitIface, IfaceNames, InternalNetList};
use super::kinds_list::{NetNames, NetSync, OpenedList, PeerList, PublishedList};
use super::kinds_log::LogReaders;
use super::kinds_named::HostPort;
use super::kinds_relay::NetRelay;
use super::kinds_scalar::{
    Addr, BoolKind, Choice, Int, MemoryExit, NetKey, NodeName, OptAddr, OptCountry, Port,
    TUNNEL_KIND,
};
use super::kinds_sites::SitesList;
use super::kinds_text::{SlotRef, TextList};
use super::kinds_used_sites::UsedSitesList;
use super::row::{row, Block, Field, Mode};
use super::value::{Computed, SettingsSlot};

/// A field of a `Settings` block (`process.field` or `net.field`) with a kind: access without capturing, so
/// the expression is extended to `'static`.
macro_rules! slot {
    (process . $field:ident, $kind:expr) => {
        slot!(@build Block::Process, process . $field, $kind)
    };
    (net . $field:ident, $kind:expr) => {
        slot!(@build Block::Net, net . $field, $kind)
    };
    (@build $tag:expr, $block:ident . $field:ident, $kind:expr) => {
        &SettingsSlot {
            get: |s| &s.$block.$field,
            set: |s, v| s.$block.$field = v,
            kind: $kind,
            block: $tag,
        }
    };
}

#[rustfmt::skip]
pub(crate) static FIELDS: &[Field] = &[
    row!("node.memory_warn_mib", FileOnly, slot!(process.node_memory_warn_mib, Int { min: 0, max: 1_048_576 })),
    row!("node.memory_exit_mib", FileOnly, &MemoryExit),
    row!("node.recv_window_fixed_kib", RestartShown, slot!(process.node_recv_window_fixed_kib, Int { min: 0, max: 65_536 })),
    row!("node.recv_budget_mib", RestartShown, slot!(process.node_recv_budget_mib, Int { min: 0, max: 65_536 })),
    row!("node.name", Live, slot!(net.node_name, NodeName)),
    row!(redacted "network.key", FileOnly, slot!(net.network_key, NetKey)),
    row!("network.label", ReadOnly, &Computed(Block::Net)),
    row!("network.masked", ReadOnly, &Computed(Block::Net)),
    row!("net.transports", FileOnly, &NetNames { names_in_choice: |n| &mut n.transports, allowed: net_names::transports }),
    row!("net.discovery", FileOnly, &NetNames { names_in_choice: |n| &mut n.discovery, allowed: net_names::discovery }),
    row!("net.sync", FileOnly, &NetSync),
    row!("net.relay", RestartShown, &NetRelay),
    row!("exit.enabled", Live, slot!(net.exit_enabled, BoolKind)),
    row!("exit.max_streams", Live, slot!(process.exit_max_streams, Int { min: 0, max: 100_000 })),
    row!("exit.stream_window_kib", Live, slot!(process.exit_stream_window_kib, Int { min: 0, max: 65_536 })),
    row!("exit.interface", Live, slot!(net.exit_interface, ExitIface)),
    row!("exit.internal_net", Live, slot!(net.exit_internal_net, InternalNetList)),
    row!("socks.enabled", RestartShown, slot!(process.socks_enabled, BoolKind)),
    row!("socks.port", RestartShown, slot!(process.socks_port, Port { min: 1024, max: 65535 })),
    row!("socks.access", RestartShown, slot!(process.socks_access, Choice { parse: ListenAccess::parse, name: ListenAccess::as_str, expected: "localhost or localnet" })),
    row!("socks.ifaces", RestartShown, slot!(process.socks_ifaces, IfaceNames)),
    row!("socks.strict", Live, slot!(process.socks_strict, BoolKind)),
    row!("proxy.net", Live, slot!(process.proxy_net, SlotRef)),
    row!("checks.enabled", Live, slot!(net.checks_enabled, BoolKind)),
    row!("checks.interval_sec", Live, slot!(net.check_interval_sec, Int { min: 30, max: 86_400 })),
    row!("checks.doh_server", RestartShown, slot!(net.doh_server, Addr)),
    row!("checks.provider_dns", RestartShown, slot!(net.provider_dns, OptAddr)),
    row!("checks.geo_markers", FileOnly, slot!(net.geo_markers, TextList { max_items: 32, max_chars: 64 })),
    row!("probe.interval_sec", Live, slot!(net.probe_interval_sec, Int { min: 5, max: 86_400 })),
    row!("probe.full_cycle", FileOnly, slot!(net.probe_full_cycle, BoolKind)),
    row!("route.exits", Live, slot!(net.route_exits, PeerList)),
    row!("route.country", Live, slot!(net.route_country, OptCountry)),
    row!("ports.published", Live, slot!(net.ports_published, PublishedList)),
    row!("ports.devices", Live, slot!(net.ports_devices, DevicesList)),
    row!("ports.sites", Live, slot!(net.ports_sites, SitesList)),
    row!("ports.used_sites", Live, slot!(net.ports_used_sites, UsedSitesList)),
    row!("ports.opened", Live, slot!(net.ports_opened, OpenedList)),
    row!("web.enabled", ReadOnly, slot!(process.web_enabled, BoolKind)),
    row!("web.port", ReadOnly, slot!(process.web_port, Port { min: 1024, max: 65535 })),
    row!("web.access", EditOnly, slot!(process.web_access, Choice { parse: ListenAccess::parse, name: ListenAccess::as_str, expected: "localhost or localnet" })),
    row!("web.ifaces", EditOnly, slot!(process.web_ifaces, IfaceNames)),
    row!("log.ring_lines", Live, slot!(process.log_ring_lines, Int { min: 200, max: 20_000 })),
    row!("log.readers", Live, slot!(net.log_readers, LogReaders)),
    row!("autostart.enabled", EditOnly, slot!(process.autostart_enabled, BoolKind)),
    row!("autostart.available", ReadOnly, &Computed(Block::Process)),
    row!("autostart.reason", ReadOnly, &Computed(Block::Process)),
    row!("tunnel.enabled", Live, slot!(process.tunnel_enabled, TUNNEL_KIND)),
    row!("tunnel.apps", Live, slot!(process.tunnel_apps, TextList { max_items: 64, max_chars: 260 })),
    row!("tunnel.apps_mode", Live, slot!(process.tunnel_apps_mode, Choice { parse: AppsMode::parse, name: AppsMode::as_str, expected: "all or selected" })),
    row!("tunnel.available", ReadOnly, &Computed(Block::Process)),
    row!("tunnel.reason", ReadOnly, &Computed(Block::Process)),
    row!("shadowsocks.enabled", RestartShown, slot!(process.shadowsocks_enabled, BoolKind)),
    row!("shadowsocks.port", RestartShown, slot!(process.shadowsocks_port, Port { min: 1024, max: 65535 })),
    row!("shadowsocks.endpoint", RestartShown, slot!(process.shadowsocks_endpoint, HostPort)),
];

#[cfg(test)]
#[path = "table_tests.rs"]
mod tests;
