//! `Core::apply_update` and `Core::apply_exits`: the handlers of `TrayCmd::Update` and `TrayCmd::ExitMenu`.
//! A child module of `core`: it sees the private fields of `Core`.

use super::{menu_facts, Core};

impl Core {
    /// `TrayCmd::Update`: remembers the view and updates the icon/menu from it.
    pub(super) fn apply_update(&mut self, view: crate::tray::app::view::View) {
        self.view = view;
        if let Some(ticker) = self.spin.follow(view) {
            ticker.spawn(self.tx.clone());
        }
        self.refresh_ui();
    }

    /// `TrayCmd::ExitMenu`: remembers the chosen exit and proxy, rebuilds the
    /// "Exit via…" submenu and updates the status line/proxy item.
    pub(super) fn apply_exits(&mut self, menu: crate::tray::app::exit_menu::ExitMenu) {
        self.last_exit = Some(menu.clone());
        self.route = menu.route.clone();
        self.proxy = menu.proxy.clone();
        self.serves_exit = menu.serves_exit;
        self.members = menu.members;
        self.relaying = menu.relaying;
        self.own_overloaded = menu.own_overloaded;
        self.note_tunnel(menu.tunnel.as_deref().cloned());
        self.flat_slot = menu.slot.clone();
        self.facts = menu_facts(&menu);
        self.offline_nets = menu
            .nets
            .iter()
            .filter(|n| !n.online && !n.joining)
            .map(|n| (n.label.clone(), n.others))
            .collect();
        let note = self.net_invite_note();
        let shown_tunnel = self.shown_tunnel(menu.tunnel.as_deref());
        if let Some(ui) = &mut self.ui {
            ui.actions.apply_exit_menu(&menu);
            let shown = note
                .as_ref()
                .map(|(slot, text)| (slot.as_str(), text.as_str()));
            ui.nets.apply(&menu, shown, &mut ui.actions);
            ui.extras.apply_notices(&menu.notices);
            ui.extras.apply_add(&menu);
            ui.tunnel.apply(shown_tunnel.as_ref());
            ui.exit_submenu.apply_exit_menu(menu);
        }
        self.refresh_ui();
    }
}
