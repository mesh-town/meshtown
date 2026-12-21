//! The "member joined" part of the event detector: it compares the member ids of consecutive snapshots
//! of the main town and says a notice for a new id. A first snapshot, a changed town and a big batch
//! only update the memory.

use std::collections::HashSet;

use serde_json::Value;

use crate::tray::app::overview::{main_slot, parse_overview, visible_slots};
use crate::tray::app::snapshot::{TrayPeer, TraySnapshot};
use crate::tray::app::tray_texts::{member_joined_body, MEMBER_JOINED_TITLE};
use crate::tray::notify::Notice;

/// More new members than this in one snapshot are a list load, not joins.
const MAX_JOINS_PER_SNAPSHOT: usize = 3;

/// The main town of a snapshot: its slot and its label.
#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::tray::app::tray_role) struct Town {
    pub(super) slot: Option<String>,
    pub(super) label: Option<String>,
}

impl Town {
    /// The main town of a state reply; a plain state document has no slot.
    pub(super) fn of_reply(state_json: &Value) -> Self {
        let Some(all) = parse_overview(state_json) else {
            return Self::default();
        };
        let visible = visible_slots(all);
        let main = main_slot(&visible);
        Self {
            slot: main.map(|s| s.slot.clone()),
            label: main.and_then(|s| s.label.clone()),
        }
    }
}

/// What the detector remembers between polls.
#[derive(Default)]
pub(super) struct MemberWatch {
    known: Option<(Option<String>, HashSet<String>)>,
    /// This run copied an invite and no join has been told since.
    pub(super) invite_copied: bool,
}

impl MemberWatch {
    /// Forgets the member list; the invite flag stays for this run.
    pub(super) fn reset(&mut self) {
        self.known = None;
    }

    pub(super) fn observe(&mut self, snap: &TraySnapshot, town: &Town) -> Option<Notice> {
        let Some(peers) = snap.peers.as_ref() else {
            self.known = None;
            return None;
        };
        let ids = member_ids(peers);
        let before = self.known.replace((town.slot.clone(), ids.clone()));
        let (slot, old) = before?;
        if slot != town.slot {
            return None;
        }
        let new: Vec<&TrayPeer> = peers.iter().filter(|p| joined(p, &old, &ids)).collect();
        if new.is_empty() || new.len() > MAX_JOINS_PER_SNAPSHOT {
            return None;
        }
        Some(self.notice(new[0], town))
    }

    fn notice(&mut self, peer: &TrayPeer, town: &Town) -> Notice {
        let name = peer
            .name
            .as_deref()
            .or(peer.id.as_deref())
            .unwrap_or("A member");
        let turn_off = std::mem::take(&mut self.invite_copied);
        let body = member_joined_body(name, town.label.as_deref(), turn_off);
        Notice::with_body(MEMBER_JOINED_TITLE, body)
    }
}

fn member_ids(peers: &[TrayPeer]) -> HashSet<String> {
    let others = peers.iter().filter(|p| !p.is_self);
    others.filter_map(|p| p.id_full.clone()).collect()
}

fn joined(peer: &TrayPeer, old: &HashSet<String>, all: &HashSet<String>) -> bool {
    let Some(id) = peer.id_full.as_ref().filter(|_| !peer.is_self) else {
        return false;
    };
    all.contains(id) && !old.contains(id)
}
