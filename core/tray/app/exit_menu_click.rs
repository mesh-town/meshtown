//! The optimistic "Exit via…" model after a click: the menu toolkit flips the pressed check mark at once,
//! while the previous choice (and "Directly") would stay marked until the next node snapshot. This
//! brick computes the check marks the way the node will have them after the edit (`edit_exits` and `next_country` in
//! `tray_role::poller_exit` has the same semantics), so the tray can re-apply the model before the node answers.

use crate::tray::app::exit_menu::{ExitItem, ExitMenu};
use crate::tray::app::nets_menu::ExitGroup;
use crate::tray::nets_click::MenuTarget;

impl ExitMenu {
    /// A copy of the model with the marks as they will be after the click: a pressed exit or country becomes
    /// the only choice of its network, pressing a chosen one clears the choice, "Directly" clears every
    /// network. Other targets leave the model as it is.
    pub fn after_click(&self, target: &MenuTarget) -> ExitMenu {
        let mut next = self.clone();
        match target {
            MenuTarget::Exit { slot, id } => next.toggle(slot.as_deref(), id),
            MenuTarget::Country { slot, code } => next.toggle_country(slot.as_deref(), code),
            MenuTarget::Directly => next.clear_all(),
            _ => {}
        }
        next
    }

    /// No network has a chosen exit or country: "Directly" is checked.
    pub fn nothing_chosen(&self) -> bool {
        let flat = self.country.is_none() && self.items.iter().all(|i| !i.checked);
        let grouped = |g: &ExitGroup| g.country.is_none() && g.items.iter().all(|i| !i.checked);
        flat && self.groups.iter().all(grouped)
    }

    /// The exits and the country of each list the click is about.
    fn lists(&mut self, slot: Option<&str>) -> Vec<(&mut Vec<ExitItem>, &mut Option<String>)> {
        let mut lists = Vec::new();
        if slot.is_none() || slot == self.slot.as_deref() {
            lists.push((&mut self.items, &mut self.country));
        }
        let groups = self
            .groups
            .iter_mut()
            .filter(|g| Some(g.slot.as_str()) == slot);
        lists.extend(groups.map(|g| (&mut g.items, &mut g.country)));
        lists
    }

    fn toggle(&mut self, slot: Option<&str>, id: &str) {
        for (items, country) in self.lists(slot) {
            toggle_list(items, country, id);
        }
    }

    fn toggle_country(&mut self, slot: Option<&str>, code: &str) {
        for (items, country) in self.lists(slot) {
            let again = country.as_deref() == Some(code);
            clear_list(items);
            *country = (!again).then(|| code.to_string());
        }
    }

    fn clear_all(&mut self) {
        clear_list(&mut self.items);
        self.country = None;
        for group in &mut self.groups {
            clear_list(&mut group.items);
            group.country = None;
        }
    }
}

/// `Toggle` on one list; an id that is not in the list changes nothing.
fn toggle_list(items: &mut [ExitItem], country: &mut Option<String>, id: &str) {
    let Some(pressed) = items.iter().find(|i| i.id_full == id) else {
        return;
    };
    let keep = !pressed.checked;
    *country = None;
    for item in items.iter_mut() {
        item.checked = keep && item.id_full == id;
    }
}

fn clear_list(items: &mut [ExitItem]) {
    for item in items.iter_mut() {
        item.checked = false;
    }
}

#[cfg(test)]
#[path = "exit_menu_click_tests.rs"]
mod tests;
