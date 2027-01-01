//! Handling a click on a menu item (`Core::handle_menu`): moved out of `core.rs` for file size.
//! A child module of `core` — it sees the private fields of `Core`.

use super::super::nets_click::{link_for, node_cmd_for, parse_menu_id, MenuTarget};
use super::super::tunnel_item::{failure_text, TUNNEL_NOTICE_TITLE};
use super::{log_tray, start_enabled, stop_enabled, Core, NodeCmd};
use crate::tray::app::snapshot::TrayTunnel;
use crate::tray::app::tray_texts::{PAGE_NO_ANSWER_TEXT, PAGE_UNAVAILABLE_TEXT};
use crate::tray::backend::PageError;

impl Core {
    /// `TrayCmd::Menu`: a click by item identifier.
    pub(super) fn handle_menu(&mut self, id: &str) {
        let target = parse_menu_id(id);
        match target {
            MenuTarget::Quit => {
                self.tray.close_window();
                self.quit.request();
            }
            MenuTarget::Node => self.click_node(),
            MenuTarget::Tunnel => self.click_tunnel(),
            // The status line, the proxy line, a network header or an unknown id — silently.
            MenuTarget::Unknown => {}
            MenuTarget::Open
            | MenuTarget::About
            | MenuTarget::Admit
            | MenuTarget::Overload
            | MenuTarget::Add
            | MenuTarget::Notice(_)
            | MenuTarget::Members(_) => self.open_page(&target),
            MenuTarget::Exit { .. } | MenuTarget::Country { .. } | MenuTarget::Directly => {
                // The commands are built from the facts as they are before the click: the
                // optimistic redraw below rewrites them.
                self.send_node_cmds(&target);
                self.apply_click(&target);
            }
            _ => self.send_node_cmds(&target),
        }
    }

    /// Shows the check marks the node will have after the click, before its snapshot arrives.
    fn apply_click(&mut self, target: &MenuTarget) {
        let Some(next) = self.last_exit.as_ref().map(|m| m.after_click(target)) else {
            return;
        };
        self.apply_exits(next);
    }

    /// Opens the page at the place the target stands for.
    fn open_page(&self, target: &MenuTarget) {
        // `None` — a race with the menu item state, not an error: silently.
        let Some(base) = (self.page_url_fn)() else {
            return;
        };
        let Some(url) = link_for(target, &base, &self.facts) else {
            return;
        };
        match self.tray.open_page(&url) {
            Ok(()) => {}
            Err(PageError::NotProven) => self.note_no_page(),
            Err(PageError::Browser(e)) => log_tray(&format!("browser did not open: {e}")),
        }
    }

    fn note_no_page(&self) {
        let body = PAGE_NO_ANSWER_TEXT.to_string();
        super::super::notify::spawn_notify_text(self.tray, PAGE_UNAVAILABLE_TEXT, body);
    }

    /// Sends what the click means to the node; an invite click also remembers the network it was for.
    fn send_node_cmds(&mut self, target: &MenuTarget) {
        if let MenuTarget::Invite(slot) = target {
            self.invite_slot = slot.clone().or_else(|| self.flat_slot.clone());
        }
        let cmds = node_cmd_for(
            target,
            self.flat_slot.as_deref(),
            self.serves_exit,
            &self.facts,
        );
        for cmd in cmds {
            let _ = self.node_cmd_tx.send(cmd);
        }
    }

    /// A handle that raises the same "Quit" request as the menu item; the platform loop keeps a clone for
    /// quit requests that do not come through the menu.
    pub fn quit_signal(&self) -> crate::tray::QuitSignal {
        self.quit.clone()
    }

    /// A handle that raises the same request as the "Open" menu item; the platform loop keeps it for a reopen
    /// of the application that does not come through the menu.
    pub fn open_request(&self) -> impl Fn() + Send + Sync + 'static {
        let tx = self.tx.clone();
        move || tx.send(super::TrayCmd::Menu(super::MENU_OPEN.to_string()))
    }

    /// `TrayCmd::MenuOpened`: asks the node poller for a snapshot now instead of at the next tick.
    pub(super) fn refresh_node(&self) {
        let _ = self.node_cmd_tx.send(NodeCmd::Refresh);
    }

    /// The block the item shows: the held click, or the snapshot's block.
    pub(super) fn shown_tunnel(&mut self, snap: Option<&TrayTunnel>) -> Option<TrayTunnel> {
        self.tunnel_hold.shown(snap, std::time::Instant::now())
    }

    /// A click on "Virtual network": the opposite of the shown mark; the item shows the asked value at once.
    fn click_tunnel(&mut self) {
        let now = std::time::Instant::now();
        let Some((cmd, shown)) = self.tunnel_hold.click(self.tunnel.as_ref(), now) else {
            return;
        };
        let _ = self.node_cmd_tx.send(cmd);
        if let Some(ui) = &mut self.ui {
            ui.tunnel.apply(Some(&shown));
        }
    }

    /// Remembers the snapshot's `tunnel` block; a move into `error` raises one notification with its text.
    pub(super) fn note_tunnel(&mut self, now: Option<crate::tray::app::snapshot::TrayTunnel>) {
        if let Some(body) = failure_text(self.tunnel.as_ref(), now.as_ref()) {
            super::super::notify::spawn_notify_text(self.tray, TUNNEL_NOTICE_TITLE, body);
        }
        self.tunnel = now;
    }

    fn click_node(&self) {
        // The poller has already exited — nobody needs the command: silently. The node is moving to
        // Starting/Stopping — the command is not sent.
        if start_enabled(self.view.node) {
            let _ = self.node_cmd_tx.send(NodeCmd::Start);
        } else if stop_enabled(self.view.node) {
            let _ = self.node_cmd_tx.send(NodeCmd::Stop);
        }
    }
}

#[cfg(test)]
#[path = "core_menu_tests.rs"]
mod tests;
