//! The tray submenu "Exit via…": a pure fold of a node snapshot selection (`TraySnapshot`) into a list of items —
//! other nodes advertising themselves as an exit (`peers[].exit`) and already chosen ones (`route.exits[]`),
//! even if offline right now. The own node is excluded from both sides of the union. The same snapshot
//! builds `route: RouteLine` (for `node_status_menu_line`) and `proxy: ProxyState` — the address of the
//! browser SOCKS5 from `socks.listen`, if `socks.enabled`, otherwise
//! "off" (the tray sets the reason on top of the snapshot, `proxy_state`).
//! `ExitItem::online` and `menu_text()` add grey color to an offline item and a red sign
//! to a chosen offline exit — `tray::exit_menu` does the coloring and applies the sign.
//! What it doesn't do: it knows nothing about HTTP or `tray-icon`/`muda` — that is `tray::exit_menu`.
//! Links: builds `ExitMenu`/`ExitItem`; `tray_role::poller` calls `exit_menu_from_snapshot` (through `views_from_state_json`) on every
//! snapshot and `disabled_exit_menu` on grey views (the node is not running — the submenu is unavailable).

use crate::web_gui::RouteMode;

use crate::tray::app::nets_menu::{ExitGroup, NetMenu};
use crate::tray::app::overview::Notice;
use crate::tray::app::proxy_state::{ProxyOff, ProxyState};
use crate::tray::app::snapshot::{TrayChosenExit, TrayMembers, TraySnapshot, TrayTunnel};
use crate::tray::app::tray_texts::EMPTY_HINT;
use crate::tray::app::view::{net_link, NetLink, RouteLine};

use super::exit_items::{exit_items, peer_exit_caption};
use super::exit_marks;

/// A ready "Exit via…" submenu list: availability, items, the status line (`route`)
/// and the browser proxy address (`proxy`) for the `MENU_PROXY` item.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExitMenu {
    pub enabled: bool,
    pub items: Vec<ExitItem>,
    /// `route.country` of the flat menu's network: any exit of this country.
    pub country: Option<String>,
    pub route: RouteLine,
    pub proxy: ProxyState,
    /// The checkbox "Allow opening sites via this computer": `exit.enabled` of the snapshot.
    pub serves_exit: bool,
    /// `members` of the snapshot: the requests to join and our own exclusion (`members_note`).
    pub members: TrayMembers,
    /// This computer's exit turns members away (`exit.load.overloaded`), in any shown network.
    pub own_overloaded: bool,
    /// `transport.relay.serving`: this node relays between other members (a line under the status line).
    pub relaying: bool,
    /// The network the flat menu shows; `None` — the main network (or no network at all).
    pub slot: Option<String>,
    /// A submenu per network; filled only when two or more networks are shown.
    pub nets: Vec<NetMenu>,
    /// The exits per network, for "Exit via…"; filled together with `nets`, then `items` is empty.
    pub groups: Vec<ExitGroup>,
    /// We may issue invites in the network the flat menu shows (false: an administered network, we are no admin).
    pub can_invite: bool,
    /// The node has a town (the snapshot shows a network). Without one the invite has nothing to invite to.
    pub in_town: bool,
    /// Networks that admins deleted, one note each, right after "Open Mesh Town…".
    pub notices: Vec<Notice>,
    /// The `tunnel` block of the snapshot; `None` hides the "Virtual network" item.
    pub tunnel: Option<Box<TrayTunnel>>,
}

impl ExitMenu {
    /// "Invite a member" can be clicked: the node runs, we may invite and there is a town to invite to.
    pub fn invite_enabled(&self) -> bool {
        self.enabled && self.can_invite && self.in_town
    }
}

/// One submenu item: a node, an identifier for tray commands, a ready label, the "chosen" mark and
/// "online" (the grey color and the red sign of an offline exit are applied by `tray::exit_menu`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExitItem {
    pub id_full: String,
    pub label: String,
    pub checked: bool,
    pub online: bool,
    /// The country of the member; the menu puts the item into the submenu of this country.
    pub country: Option<String>,
}

/// The sign next to a chosen exit that is offline.
pub const OFFLINE_EXIT_MARK: &str = "🔴";

impl ExitMenu {
    /// An inactive hint instead of the member list when there are no exits.
    pub fn empty_hint(&self) -> Option<&'static str> {
        let grouped = self
            .groups
            .iter()
            .any(|g| !g.items.is_empty() || g.country.is_some());
        let flat = !self.items.is_empty() || self.country.is_some();
        (!flat && !grouped).then_some(EMPTY_HINT)
    }
}

impl ExitItem {
    /// The menu label: a chosen offline exit gets a red sign and a space in front,
    /// other items are shown as `label` has them.
    pub fn menu_text(&self) -> String {
        if self.checked && !self.online {
            format!("{OFFLINE_EXIT_MARK} {}", self.label)
        } else {
            self.label.clone()
        }
    }
}

/// The submenu is unavailable (the node is not running). Used on grey views. `proxy` is the proxy
/// address from the settings file (`None` — the proxy is off there): the proxy line in the menu doesn't depend on
/// whether the node is alive.
pub fn disabled_exit_menu(proxy: ProxyState) -> ExitMenu {
    ExitMenu {
        enabled: false,
        items: Vec::new(),
        country: None,
        route: RouteLine::Direct,
        proxy,
        serves_exit: false,
        members: TrayMembers::default(),
        own_overloaded: false,
        relaying: false,
        slot: None,
        nets: Vec::new(),
        groups: Vec::new(),
        can_invite: true,
        in_town: false,
        notices: Vec::new(),
        tunnel: None,
    }
}

/// Snapshot → submenu. The sanity gate is the same as in `color_facts`: no `node` object
/// means this is not a node snapshot at all (serialization failed or the node hasn't answered yet) — unavailable.
/// A valid snapshot without `route` (an old node) is available, but the list is empty: there is neither a choice nor
/// exit advertising without this field.
pub fn exit_menu_from_snapshot(snap: &TraySnapshot) -> ExitMenu {
    let Some(node) = snap.node.as_ref() else {
        return disabled_exit_menu(ProxyState::Off(ProxyOff::DisabledInSettings));
    };
    let own_id = node.id_full.as_str();

    ExitMenu {
        enabled: !snap.members.me_excluded,
        items: exit_items(snap, own_id),
        country: snap.route.country.clone(),
        route: route_line(snap),
        proxy: ProxyState::of_snapshot(&snap.socks),
        serves_exit: snap.exit.enabled,
        members: snap.members,
        own_overloaded: snap.own_exit_overloaded(),
        relaying: snap.transport.relay.serving,
        slot: None,
        nets: Vec::new(),
        groups: Vec::new(),
        can_invite: true,
        in_town: !matches!(net_link(snap), NetLink::NoNetwork),
        notices: Vec::new(),
        tunnel: snap.tunnel.clone().map(Box::new),
    }
}

/// `route.state`/`route.exits[]` of the snapshot → `RouteLine`. No `route` at all (an old snapshot) —
/// like an empty choice: `Direct`.
fn route_line(snap: &TraySnapshot) -> RouteLine {
    let route = &snap.route;
    let exits = route.exits.as_slice();
    match route.state {
        RouteMode::Exit => exits
            .iter()
            .find(|e| e.active)
            .map(|e| via_line(snap, e))
            .unwrap_or(RouteLine::Direct),
        RouteMode::Unavailable if exits.len() == 1 => {
            RouteLine::Unavailable(Some(exit_route_label(&exits[0])))
        }
        RouteMode::Unavailable => RouteLine::Unavailable(None),
        RouteMode::Direct => RouteLine::Direct,
    }
}

/// The exit is online and chosen: `ViaRelay` when the snapshot says our path to it is `relay`.
fn via_line(snap: &TraySnapshot, exit: &TrayChosenExit) -> RouteLine {
    let name = exit_route_label(exit);
    let peers = snap.peers.as_deref().unwrap_or_default();
    let relayed = peers.iter().any(|p| {
        p.id_full.is_some() && p.id_full == exit.id_full && p.path.as_deref() == Some("relay")
    });
    exit_marks::via_variant(name, exit.busy, relayed)
}

/// The label of the chosen exit in the first menu line — the same as the submenu item's, but without
/// the "offline" mark (the line writes it itself): "name · CODE" or "member {id}".
fn exit_route_label(exit: &TrayChosenExit) -> String {
    let id = exit.id.as_deref().unwrap_or("");
    peer_exit_caption(exit.name.as_deref(), id, true, exit.country.as_deref())
}

#[cfg(test)]
#[path = "exit_menu_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "exit_menu_text_tests.rs"]
mod text_tests;

#[cfg(test)]
#[path = "exit_menu_country_tests.rs"]
mod country_tests;

#[cfg(test)]
#[path = "exit_menu_route_tests.rs"]
mod route_tests;
