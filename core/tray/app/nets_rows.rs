//! Rows of the nested network menu as plain data: what each submenu and the "Exit via…" list contain. The tray applies
//! the rows to `muda`; nothing here touches the OS menu.

use super::exit_countries::country_rows;
use super::exit_menu::ExitMenu;
use super::nets_menu::{ExitGroup, NetMenu, PeerRow};
use super::nets_texts::{
    more_peers_text, net_invite_admins_only_text, open_members_text, peer_offline_row_text,
    peer_online_text, serve_text, MAX_PEER_ROWS, NET_INVITE_TEXT,
};
use super::tray_texts::OVERLOADED_TAIL;

/// What a row is in the menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowKind {
    Item,
    Check,
    Separator,
    /// An inactive title line.
    Header,
    /// A row that opens its own list of rows.
    Submenu,
}

/// One row of a submenu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RowSpec {
    pub id: String,
    pub text: String,
    pub kind: RowKind,
    pub checked: bool,
    pub enabled: bool,
    /// Drawn in the dimmed style.
    pub secondary: bool,
    /// The rows of a `Submenu`; empty for other kinds.
    pub children: Vec<RowSpec>,
}

impl RowSpec {
    pub(super) fn new(id: String, text: String, kind: RowKind) -> Self {
        Self {
            id,
            text,
            kind,
            checked: false,
            enabled: true,
            secondary: false,
            children: Vec::new(),
        }
    }

    pub(super) fn separator() -> Self {
        Self::new(String::new(), String::new(), RowKind::Separator)
    }

    fn header(id: String, text: String) -> Self {
        Self {
            enabled: false,
            ..Self::new(id, text, RowKind::Header)
        }
    }
}

/// The rows of "Exit via…" below the permanent "Directly" row: the countries, or a titled group of countries
/// per network when two or more networks have exits.
pub fn exit_rows(menu: &ExitMenu) -> Vec<RowSpec> {
    if let Some(hint) = menu.empty_hint() {
        return vec![RowSpec {
            enabled: false,
            ..RowSpec::new("exit:hint".to_string(), hint.to_string(), RowKind::Item)
        }];
    }
    if menu.groups.len() >= 2 {
        return grouped_exit_rows(&menu.groups);
    }
    country_rows(&menu.items, menu.country.as_deref(), "")
}

fn grouped_exit_rows(groups: &[ExitGroup]) -> Vec<RowSpec> {
    let mut rows: Vec<RowSpec> = Vec::new();
    let shown = |g: &&ExitGroup| !g.items.is_empty() || g.country.is_some();
    for group in groups.iter().filter(shown) {
        if !rows.is_empty() {
            rows.push(RowSpec::separator());
        }
        rows.push(RowSpec::header(
            format!("net:{}", group.slot),
            group.title.clone(),
        ));
        let prefix = format!("{}:", group.slot);
        let country = group.country.as_deref();
        rows.extend(country_rows(&group.items, country, &prefix));
    }
    rows
}

/// The content of one network submenu. `note` replaces the text of the "Invite a member" row after a copy.
pub fn net_rows(net: &NetMenu, note: Option<&str>) -> Vec<RowSpec> {
    let slot = &net.slot;
    let mut rows = vec![
        RowSpec::header(format!("net:{slot}"), net.title.clone()),
        RowSpec::separator(),
    ];
    rows.extend(peer_lines(net));
    rows.push(RowSpec::new(
        format!("members:{slot}"),
        open_members_text(&net.label),
        RowKind::Item,
    ));
    rows.push(RowSpec::separator());
    rows.push(invite_row(net, note));
    rows.push(RowSpec {
        checked: net.serves_exit,
        ..RowSpec::new(
            format!("serve:{slot}"),
            serve_text(&net.label),
            RowKind::Check,
        )
    });
    if net.joining {
        rows.iter_mut().for_each(|row| row.enabled = false);
    }
    rows
}

/// The invite row: a note of a click wins; a member of an administered network sees a grey explanation instead.
fn invite_row(net: &NetMenu, note: Option<&str>) -> RowSpec {
    let id = format!("invite:{}", net.slot);
    let grey = note.is_none() && net.invite_admins_only;
    let text = match (note, grey) {
        (None, true) => net_invite_admins_only_text(&net.label),
        _ => note.unwrap_or(NET_INVITE_TEXT).to_string(),
    };
    RowSpec {
        enabled: !grey,
        ..RowSpec::new(id, text, RowKind::Item)
    }
}

fn peer_lines(net: &NetMenu) -> Vec<RowSpec> {
    let id = format!("peer:{}", net.slot);
    let mut rows: Vec<RowSpec> = net
        .peers
        .iter()
        .take(MAX_PEER_ROWS)
        .map(|peer| peer_line(&id, peer))
        .collect();
    let rest = net.peers.len().saturating_sub(MAX_PEER_ROWS) + net.peers_more;
    if rest > 0 {
        rows.push(RowSpec::new(id, more_peers_text(rest), RowKind::Item));
    }
    if !rows.is_empty() {
        rows.push(RowSpec::separator());
    }
    rows
}

fn peer_line(id: &str, peer: &PeerRow) -> RowSpec {
    let country = peer.country.as_deref();
    let text = match peer.online {
        true => peer_online_text(&peer.name, country),
        false => peer_offline_row_text(&peer.name, country),
    };
    let tail = if peer.overloaded { OVERLOADED_TAIL } else { "" };
    RowSpec {
        secondary: !peer.online,
        ..RowSpec::new(id.to_string(), format!("{text}{tail}"), RowKind::Item)
    }
}

/// The shape of the nested menu: a submenu is rebuilt only when this key changes, otherwise its texts are updated in place.
pub fn layout_key(menu: &ExitMenu) -> String {
    let parts: Vec<String> = menu
        .nets
        .iter()
        .map(|net| format!("{}:{}", net.slot, net_rows(net, None).len()))
        .collect();
    parts.join(",")
}

#[cfg(test)]
#[path = "nets_rows_tests.rs"]
mod tests;
