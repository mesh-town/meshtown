//! The list of networks for `/api/state` and the selection of addresses open to the network's devices.

use super::access::{is_client_allowed, lan_addrs_pick, IfaceAddr};
use super::iface_gate::{judge_iface, By, IfaceView};
use super::iface_kind::{kind_of, IfaceKind};
use crate::config::config_file::{IfaceFilter, ListenAccess};

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub(crate) struct NetEntry {
    pub name: String,
    pub addrs: Vec<String>,
    pub default_route: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<IfaceKind>,
    pub present: bool,
    pub open: bool,
    pub by: By,
}

/// Which listener the list describes. The page opens only the addresses of a network; the proxy
/// listens on every address and also admits tunnels.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Side {
    Page,
    Proxy,
}

/// The interface has an address the page can listen on.
fn has_page_addr(view: &IfaceView, name: &str) -> bool {
    let own = view.addrs.iter().filter(|a| a.name == name);
    let all = own.map(|a| (a.name.clone(), a.ip)).collect();
    !lan_addrs_pick(all, None).is_empty()
}

fn entry(
    side: Side,
    mode: ListenAccess,
    filter: &IfaceFilter,
    view: &IfaceView,
    name: &str,
) -> NetEntry {
    let (verdict, by, _) = judge_iface(mode, filter, view, Some(name)).meta();
    let open = verdict && (side == Side::Proxy || has_page_addr(view, name));
    let addrs = view.addrs.iter().filter(|a| a.name == name);
    NetEntry {
        name: name.to_string(),
        addrs: addrs.map(|a| a.ip.to_string()).collect(),
        default_route: view.default_iface() == Some(name),
        kind: kind_of(name),
        present: true,
        open,
        by,
    }
}

fn absent(name: &str) -> NetEntry {
    NetEntry {
        name: name.to_string(),
        addrs: Vec::new(),
        default_route: false,
        kind: kind_of(name),
        present: false,
        open: false,
        by: By::List,
    }
}

fn view_names(view: &IfaceView) -> Vec<&str> {
    let default = view.default_iface();
    let mut names: Vec<&str> = view.addrs.iter().map(|a| a.name.as_str()).collect();
    names.sort_by_key(|n| (Some(*n) != default, *n));
    names.dedup();
    names
}

#[cfg(test)]
/// The networks of the page: default route first, then by name; then the names from the list that are absent.
pub(crate) fn networks(
    mode: ListenAccess,
    filter: &IfaceFilter,
    view: &IfaceView,
) -> Vec<NetEntry> {
    networks_of(Side::Page, mode, filter, view)
}

/// The machine's networks as seen by one listener.
pub(crate) fn networks_of(
    side: Side,
    mode: ListenAccess,
    filter: &IfaceFilter,
    view: &IfaceView,
) -> Vec<NetEntry> {
    let names = view_names(view);
    let mut out: Vec<NetEntry> = names
        .iter()
        .map(|n| entry(side, mode, filter, view, n))
        .collect();
    if let IfaceFilter::Only(listed) = filter {
        let missing = listed.iter().filter(|n| !names.contains(&n.as_str()));
        out.extend(missing.map(|n| absent(n)));
    }
    out
}

/// From `lan_addrs()` — only the addresses of admitted interfaces; order is kept.
pub(crate) fn admitted_lan(
    mode: ListenAccess,
    filter: &IfaceFilter,
    view: &IfaceView,
    lan: Vec<IfaceAddr>,
) -> Vec<IfaceAddr> {
    let admitted = |name: &str| judge_iface(mode, filter, view, Some(name)).meta().0;
    lan.into_iter().filter(|(name, _)| admitted(name)).collect()
}

/// Addresses the page never opens on: not loopback, not a tunnel, not private, not CGNAT (`100.64.0.0/10`).
pub(crate) fn public_addrs(view: &IfaceView) -> Vec<IfaceAddr> {
    let is_public = |a: &&super::iface_gate::ViewAddr| {
        let cgnat = a.ip.octets()[0] == 100 && (a.ip.octets()[1] & 0xC0) == 64;
        let local = is_client_allowed(ListenAccess::Localnet, a.ip.into());
        let tunnel = kind_of(&a.name) == Some(IfaceKind::Tunnel) || a.name.starts_with("mthold");
        !tunnel && !local && !cgnat
    };
    let pub_addrs = view.addrs.iter().filter(is_public);
    pub_addrs.map(|a| (a.name.clone(), a.ip)).collect()
}

#[cfg(test)]
#[path = "iface_nets_tests.rs"]
mod tests;
