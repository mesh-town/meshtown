//! Ready-made and assembled tray views: grey by default and three common ones per phase. Shared between
//! `poller.rs` and `poller_phase.rs`/`poller_stop.rs` — hence `pub(super)`.

use crate::gui::tray::app::exit_menu::{exit_menu_from_snapshot, ExitMenu};
use crate::gui::tray::app::nets_menu::{groups_from_slots, nets_from_slots};
use crate::gui::tray::app::overview::{
    main_slot, parse_notices, parse_overview, visible_slots, SlotView,
};
use crate::gui::tray::app::proxy_state::ProxyState;
use crate::gui::tray::app::snapshot::TraySnapshot;
use crate::gui::tray::app::view::{
    self, NetLink, NodeState, PageState, RouteLine, TrayColor, View,
};
use crate::gui::tray::app::view_disk;
use crate::gui::tray::app::view_ring::{self, Ring};

pub(super) fn grey_view(page: PageState, node: NodeState) -> View {
    View {
        color: TrayColor::Grey,
        page,
        node,
        ring: Ring::EMPTY,
        disk: None,
        net: NetLink::NoNetwork,
        strict: false,
    }
}

/// A view from a `GET /api/state` snapshot (200): the color from the facts, the page is ready, the node is running.
pub(super) fn snapshot_view(snap: &TraySnapshot) -> View {
    snapshot_view_nets(snap, false)
}

/// Like `snapshot_view`, for a node with several networks: when any network is online the icon is not grey and the
/// link is `Joined`, whatever the snapshot of the shown network says.
pub(super) fn snapshot_view_nets(snap: &TraySnapshot, any_online: bool) -> View {
    let color = view::tray_color(online_facts(snap, any_online));
    let net = match any_online {
        true => NetLink::Joined,
        false => view::net_link(snap),
    };
    View {
        color,
        page: PageState::Ready,
        node: NodeState::Running,
        ring: view_ring::ring_of(snap),
        disk: view_disk::disk_of(snap),
        net,
        strict: snap.socks.strict,
    }
}

fn online_facts(snap: &TraySnapshot, any_online: bool) -> Option<view::ColorFacts> {
    let facts = view::color_facts(snap)?;
    Some(view::ColorFacts {
        online: facts.online || any_online,
        ..facts
    })
}

/// The parsing boundary: the node reply (200) is parsed once, and from it the "Exit via…" submenu and the
/// icon view. A reply with the `nets` and `slots` arrays is the summary of all networks. Any other reply gives
/// `None`: the caller shows "node is not responding".
///
/// A snapshot says nothing about the reason for a disabled proxy: the tray's `--no-socks` flag (`tray_proxy_plan`) is added on top.
pub(super) fn views_from_state_json(
    state_json: &serde_json::Value,
    tray_proxy_plan: &ProxyState,
) -> Option<(ExitMenu, View)> {
    let all = parse_overview(state_json)?;
    let (mut menu, view) = views_from_overview(&all, tray_proxy_plan);
    menu.notices = parse_notices(state_json);
    Some((menu, view))
}

fn views_from_state(
    state_json: &serde_json::Value,
    tray_proxy_plan: &ProxyState,
) -> (ExitMenu, View) {
    let snap = TraySnapshot::from_value(state_json);
    let mut menu = exit_menu_from_snapshot(&snap);
    menu.proxy = menu.proxy.with_flag_reason_from(tray_proxy_plan);
    (menu, snapshot_view(&snap))
}

fn views_from_overview(all: &[SlotView], tray_proxy_plan: &ProxyState) -> (ExitMenu, View) {
    let vis = visible_slots(all.to_vec());
    let Some(main) = main_slot(&vis) else {
        return views_from_state(&fallback_state(all), tray_proxy_plan);
    };
    let any_online = vis.iter().any(|s| s.status == "online");
    let snap = TraySnapshot::from_value(&main.state);
    let mut menu = exit_menu_from_snapshot(&snap);
    menu.slot = Some(main.slot.clone());
    menu.can_invite = main.can_invite;
    menu.proxy = proxy_of(all, &snap).with_flag_reason_from(tray_proxy_plan);
    if vis.len() >= 2 {
        nest(&mut menu, &vis, main);
    }
    let mut view = snapshot_view_nets(&snap, any_online);
    view.ring = view.ring.with_badge(own_overload(&vis));
    (menu, view)
}

/// This computer's exit is overloaded in any visible network (the load is one per process, but the exit may be on
/// only in a network that does not carry the proxy).
fn own_overload(vis: &[SlotView]) -> bool {
    let overloaded = |s: &SlotView| TraySnapshot::from_value(&s.state).own_exit_overloaded();
    vis.iter().any(overloaded)
}

/// The state shown when no network is visible: the first slot that has a state (the host lists the main slot first).
fn fallback_state(all: &[SlotView]) -> serde_json::Value {
    let first = all.iter().find(|s| s.state.is_object());
    first.map(|s| s.state.clone()).unwrap_or_default()
}

/// The proxy line comes from the network that carries the proxy, even a hidden one.
fn proxy_of(all: &[SlotView], shown: &TraySnapshot) -> ProxyState {
    let carrier = all.iter().find(|s| s.proxy && s.state.is_object());
    match carrier {
        Some(s) => ProxyState::of_snapshot(&TraySnapshot::from_value(&s.state).socks),
        None => ProxyState::of_snapshot(&shown.socks),
    }
}

/// Two or more networks: submenus and exit groups instead of the flat list, requests summed over the networks.
fn nest(menu: &mut ExitMenu, vis: &[SlotView], main: &SlotView) {
    menu.slot = None;
    menu.items = Vec::new();
    menu.nets = nets_from_slots(vis);
    menu.groups = groups_from_slots(vis);
    menu.own_overloaded = own_overload(vis);
    menu.members.admitting = vis.iter().map(|s| u64::from(s.members_admitting)).sum();
    menu.route = via_in_net(menu.route.clone(), main);
}

/// `via peer-one` becomes `via peer-one (friends)`: with several networks the line names the network of the exit.
fn via_in_net(route: RouteLine, main: &SlotView) -> RouteLine {
    match (route, &main.label) {
        (RouteLine::Via(name), Some(label)) => RouteLine::Via(format!("{name} ({label})")),
        (RouteLine::ViaRelay(name), Some(label)) => {
            RouteLine::ViaRelay(format!("{name} ({label})"))
        }
        (RouteLine::ViaBusy(name), Some(label)) => RouteLine::ViaBusy(format!("{name} ({label})")),
        (route, _) => route,
    }
}

pub(super) const ABSENT_VIEW: View = View {
    color: TrayColor::Grey,
    page: PageState::Unavailable,
    node: NodeState::Absent,
    ring: Ring::EMPTY,
    disk: None,
    net: NetLink::NoNetwork,
    strict: false,
};
pub(super) const STOPPING_VIEW: View = View {
    color: TrayColor::Grey,
    page: PageState::Unavailable,
    node: NodeState::Stopping,
    ring: Ring::EMPTY,
    disk: None,
    net: NetLink::NoNetwork,
    strict: false,
};
pub(super) const RUNNING_UNAVAILABLE_VIEW: View = View {
    color: TrayColor::Grey,
    page: PageState::Unavailable,
    node: NodeState::Running,
    ring: Ring::EMPTY,
    disk: None,
    net: NetLink::NoNetwork,
    strict: false,
};

#[cfg(test)]
#[path = "views_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "views_fallback_tests.rs"]
mod fallback_tests;

#[cfg(test)]
#[path = "views_offline_tests.rs"]
mod offline_tests;
