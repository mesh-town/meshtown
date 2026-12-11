//! The "Virtual network" menu checkbox: shown next to the "Exit via…" submenu only while the node reports a `tunnel`
//! block in its snapshot, removed otherwise.
//!
//! What it does: pure rules (`view`, `click_cmd`, `failure_text`, `body`) and the live item (`TunnelUi`).
//! What it does not do: it talks to no node — a click becomes `NodeCmd::SetTunnel`, sent by `Core`.
//! Links: `Core::apply_exits` calls `TunnelUi::apply`; the click is `MENU_TUNNEL` in `core_menu`; the poller
//! writes `body` in `app::tray_role::poller_tunnel`.

use tray_icon::menu::{CheckMenuItem, Menu};

use super::exit_menu::SUBMENU_ID;
use super::node_cmd::NodeCmd;
use crate::config::config_file::fields::tunnel_available;
use crate::gui::tray::app::snapshot::TrayTunnel;

/// Identifier of the checkbox.
pub(crate) const MENU_TUNNEL: &str = "tunnel";
/// The label; the mode is called "Virtual network" everywhere.
pub(crate) const TUNNEL_TEXT: &str = "Virtual network";
/// The label while the tunnel starts.
pub(crate) const TUNNEL_STARTING_TEXT: &str = "Virtual network (starting…)";
/// The title of the notification about a failed tunnel.
pub(crate) const TUNNEL_NOTICE_TITLE: &str = "Mesh Town — virtual network";

/// What the checkbox shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TunnelView {
    pub(crate) checked: bool,
    pub(crate) enabled: bool,
    pub(crate) text: &'static str,
}

/// The checkbox for a `tunnel` block; `None` (no block) — no item. Checked when the user asked for the tunnel
/// and it neither failed nor needs repair; always clickable, and says "starting" while it starts.
pub(crate) fn view(tunnel: Option<&TrayTunnel>) -> Option<TunnelView> {
    let t = tunnel?;
    let broken = matches!(t.status.as_str(), "error" | "needs_repair");
    let starting = t.status == "starting";
    Some(TunnelView {
        checked: t.enabled && !broken,
        enabled: true,
        text: if starting {
            TUNNEL_STARTING_TEXT
        } else {
            TUNNEL_TEXT
        },
    })
}

/// Like `view`, but nothing where the VPN mode is unavailable (anything but Windows): the item is not offered.
pub(crate) fn view_where(available: bool, tunnel: Option<&TrayTunnel>) -> Option<TunnelView> {
    view(tunnel.filter(|_| available))
}

/// A click: the opposite of the shown mark; nothing without the block.
pub(crate) fn click_cmd(tunnel: Option<&TrayTunnel>) -> Option<NodeCmd> {
    view(tunnel).map(|v| NodeCmd::SetTunnel(!v.checked))
}

/// The text for the notification when the tunnel has just moved into `error`; `None` otherwise.
pub(crate) fn failure_text(
    before: Option<&TrayTunnel>,
    now: Option<&TrayTunnel>,
) -> Option<String> {
    let failed = |t: Option<&TrayTunnel>| t.is_some_and(|t| t.status == "error");
    let now = now.filter(|_| failed(now) && !failed(before))?;
    Some(
        now.error
            .clone()
            .unwrap_or_else(|| "The virtual network failed.".to_string()),
    )
}

/// Body of `PUT /api/config` for the checkbox: only `tunnel.enabled` under `rev`.
pub(crate) fn body(rev: u64, on: bool) -> Vec<u8> {
    serde_json::json!({"rev": rev, "config": {"tunnel": {"enabled": on}}})
        .to_string()
        .into_bytes()
}

/// The live item: inserted right after the "Exit via…" submenu, removed when the block disappears.
pub(super) struct TunnelUi {
    menu: Menu,
    item: Option<CheckMenuItem>,
}

impl TunnelUi {
    pub(super) fn new(menu: Menu) -> TunnelUi {
        TunnelUi { menu, item: None }
    }

    pub(super) fn apply(&mut self, tunnel: Option<&TrayTunnel>) {
        match (view_where(tunnel_available(), tunnel), self.item.as_ref()) {
            (Some(v), Some(item)) => {
                item.set_checked(v.checked);
                item.set_enabled(v.enabled);
                item.set_text(v.text);
            }
            (Some(v), None) => self.show(v),
            (None, Some(_)) => self.hide(),
            (None, None) => {}
        }
    }

    fn show(&mut self, v: TunnelView) {
        let item = CheckMenuItem::with_id(MENU_TUNNEL, v.text, v.enabled, v.checked, None);
        let at = self
            .menu
            .items()
            .iter()
            .position(|i| i.id().0 == SUBMENU_ID)
            .map_or(0, |i| i + 1);
        match self.menu.insert(&item, at) {
            Ok(()) => self.item = Some(item),
            Err(e) => super::log_tray(&format!("tunnel item: {e}")),
        }
    }

    fn hide(&mut self) {
        if let Some(item) = self.item.take() {
            let _ = self.menu.remove(&item);
        }
    }
}

#[cfg(test)]
#[path = "tunnel_item_tests.rs"]
mod tests;
