//! The exits of one snapshot as menu items: the chosen exits, then the members that offer an exit.
//! An item label has no country: the menu shows the country as the submenu title. The status line does show it,
//! and takes its caption from `peer_exit_caption` too.
//! What it does not do: it does not group by country (`exit_countries`) and touches no menu.
//! Links: `exit_menu` calls `exit_items` and `peer_exit_caption`.

use crate::tray::app::snapshot::{TrayChosenExit, TrayPeer, TraySnapshot};
use crate::tray::app::tray_texts::{peer_offline_text, peer_unnamed_text};

use super::exit_marks;
use super::exit_menu::ExitItem;

/// The submenu items: chosen exits first, then advertising peers, without our own node and duplicates.
pub(super) fn exit_items(snap: &TraySnapshot, own_id: &str) -> Vec<ExitItem> {
    let mut items: Vec<ExitItem> = Vec::new();
    for exit in snap.route.exits.iter().filter_map(chosen_exit_item) {
        push_unless_own_or_duplicate(&mut items, exit, own_id);
    }
    for item in advertising_exit_items(snap) {
        push_unless_own_or_duplicate(&mut items, item, own_id);
    }
    items
}

/// Other nodes advertising themselves as an exit (`peers[].exit`) are not marked here; the "chosen"
/// mark appears through dedup with `route.exits` in `push_unless_own_or_duplicate`.
fn advertising_exit_items(snap: &TraySnapshot) -> Vec<ExitItem> {
    let peers = snap.peers.as_deref().unwrap_or_default();
    peers
        .iter()
        .filter(|p| advertises_exit(p))
        .filter_map(peer_item)
        .collect()
}

fn advertises_exit(peer: &TrayPeer) -> bool {
    !peer.is_self && peer.exit
}

/// An already chosen exit (`route.exits[]`; an old config may hold several) — in
/// config order, even offline; without `id_full` there is no item.
fn chosen_exit_item(exit: &TrayChosenExit) -> Option<ExitItem> {
    // The owner did not choose this exit by name: it stays unmarked among the others.
    if exit.by_country {
        return None;
    }
    let id_full = exit.id_full.clone()?;
    let id = exit.id.as_deref().unwrap_or(&id_full);
    let caption = peer_exit_caption(exit.name.as_deref(), id, exit.online, None);
    Some(ExitItem {
        id_full,
        label: exit_marks::chosen_label(caption, exit.online, exit.busy),
        checked: true,
        online: exit.online,
        country: exit.country.clone(),
    })
}

fn peer_item(peer: &TrayPeer) -> Option<ExitItem> {
    let id_full = peer.id_full.clone()?;
    let id = peer.id.as_deref().unwrap_or(&id_full);
    let caption = peer_exit_caption(peer.name.as_deref(), id, peer.online, None);
    let overloaded = peer.overloaded.is_some();
    Some(ExitItem {
        id_full,
        label: exit_marks::peer_label(caption, peer.online, overloaded),
        checked: false,
        online: peer.online,
        country: peer.country.clone(),
    })
}

/// The node name or "member <short id>" if there is no name, then the country code (an old
/// node without a `country` field in JSON — a label without a country, a non-string value too); offline —
/// a suffix after the country (another node gets a name in the handshake when
/// connecting and may be without one — for example known only from the address cache on disk, where
/// there is no name at all — the label must not stay empty).
pub(super) fn peer_exit_caption(
    name: Option<&str>,
    id: &str,
    online: bool,
    country: Option<&str>,
) -> String {
    let base = match name {
        Some(n) => n.to_string(),
        None => peer_unnamed_text(id),
    };
    let base = match country {
        Some(c) => format!("{base} · {c}"),
        None => base,
    };
    if online {
        base
    } else {
        peer_offline_text(&base)
    }
}

/// Adds an item if it is not the own node and no such `id_full` is in the list yet (the first one is from
/// `chosen_exits`, so the chosen one wins on duplication).
fn push_unless_own_or_duplicate(items: &mut Vec<ExitItem>, item: ExitItem, own_id: &str) {
    if item.id_full == own_id {
        return;
    }
    if items.iter().any(|i| i.id_full == item.id_full) {
        return;
    }
    items.push(item);
}
