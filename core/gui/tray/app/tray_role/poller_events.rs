//! Notifications about important events: the detector compares the snapshots of consecutive polls and says
//! each event once per transition — a lost exit, a node offline for long, a newer release among the members.
//! It is a plain value: no clock and no I/O, the caller passes the snapshot and the time.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::gui::tray::app::local_api::{ApiError, Reply};
use crate::gui::tray::app::overview::{main_slot, parse_overview, visible_slots};
use crate::gui::tray::app::snapshot::{TrayChosenExit, TrayNodeStatus, TraySnapshot};
use crate::gui::tray::app::tray_texts::{
    exit_back_body, exit_lost_body, offline_body, update_body, EXIT_BACK_TITLE, EXIT_LOST_TITLE,
    OFFLINE_TITLE, UPDATE_TITLE,
};
use crate::gui::tray::notify::Notice;

use super::poller::Poller;
use super::poller_phase::Phase;

impl Poller {
    /// Feeds the detector with the snapshot of a good reply and sends the notices it returns.
    pub(super) fn watch_events(&mut self, state_json: &Value) {
        let Some(snap) = full_snapshot(state_json) else {
            return;
        };
        let now = tokio::time::Instant::now().into_std();
        for notice in self.events.observe(&snap, now) {
            (self.notify_fn)(notice);
        }
    }

    /// `watch_events` for a reply that holds a state document; other replies are skipped.
    pub(super) fn watch_reply_events(&mut self, reply: &Result<Reply, ApiError>) {
        if let Ok(Reply::Ok(state)) = reply {
            self.watch_events(state);
        }
    }

    /// No live snapshot (no node, a busy port, switched off): the transitions in progress are forgotten.
    pub(super) fn reset_events_without_node(&mut self, phase: &Phase) {
        let live = matches!(phase, Phase::OwnNode { .. } | Phase::ForeignNode { .. });
        if !live {
            self.events.reset();
        }
    }
}

/// The full `/api/state` snapshot of a reply: the document itself, or the main network's one inside
/// the summary of networks; `None` when the summary has no state for it.
fn full_snapshot(state_json: &Value) -> Option<TraySnapshot> {
    let Some(all) = parse_overview(state_json) else {
        return Some(TraySnapshot::from_value(state_json));
    };
    let visible = visible_slots(all);
    let slot = main_slot(&visible)?;
    slot.state
        .is_object()
        .then(|| TraySnapshot::from_value(&slot.state))
}

/// The names of the exits, joined by commas; an exit without a name shows its id.
fn exit_names<'a>(exits: impl Iterator<Item = &'a TrayChosenExit>) -> String {
    let names = exits.map(|e| e.name.as_deref().or(e.id.as_deref()).unwrap_or("Exit"));
    names.collect::<Vec<_>>().join(", ")
}

/// How long the node must stay offline before the notice.
pub(super) const OFFLINE_NOTICE_AFTER: Duration = Duration::from_secs(5 * 60);
/// How many polls in a row without an online exit make it lost.
const EXIT_LOST_AFTER_POLLS: u32 = 2;

/// The state between polls.
#[derive(Default)]
pub(super) struct EventDetector {
    exit_seen_online: bool,
    exit_dark_polls: u32,
    exit_lost_names: Option<String>,
    offline_since: Option<Instant>,
    offline_told: bool,
    told_versions: HashSet<String>,
}

impl EventDetector {
    /// Forgets the transitions in progress (no live snapshot); the versions already told stay told for this run.
    pub(super) fn reset(&mut self) {
        let told_versions = std::mem::take(&mut self.told_versions);
        *self = Self {
            told_versions,
            ..Self::default()
        };
    }

    /// The notices that this snapshot, taken at `now`, adds to the previous ones.
    pub(super) fn observe(&mut self, snap: &TraySnapshot, now: Instant) -> Vec<Notice> {
        let mut out = Vec::new();
        out.extend(self.observe_exits(snap));
        out.extend(self.observe_offline(snap, now));
        out.extend(self.observe_version(snap));
        out
    }

    fn observe_exits(&mut self, snap: &TraySnapshot) -> Option<Notice> {
        let exits = &snap.route.exits;
        if exits.is_empty() {
            self.exit_seen_online = false;
            self.exit_dark_polls = 0;
            self.exit_lost_names = None;
            return None;
        }
        if exits.iter().any(|e| e.online) {
            self.exit_seen_online = true;
            self.exit_dark_polls = 0;
            self.exit_lost_names.take()?;
            let names = exit_names(exits.iter().filter(|e| e.online));
            return Some(Notice::with_body(EXIT_BACK_TITLE, exit_back_body(&names)));
        }
        self.exit_dark_polls += 1;
        let lost = self.exit_seen_online
            && self.exit_dark_polls >= EXIT_LOST_AFTER_POLLS
            && self.exit_lost_names.is_none();
        if !lost {
            return None;
        }
        let names = exit_names(exits.iter());
        self.exit_lost_names = Some(names.clone());
        let body = exit_lost_body(&names, snap.socks.strict);
        Some(Notice::with_body(EXIT_LOST_TITLE, body))
    }

    fn observe_offline(&mut self, snap: &TraySnapshot, now: Instant) -> Option<Notice> {
        let status = snap.node.as_ref().and_then(|n| n.status);
        match status {
            Some(TrayNodeStatus::Offline) => {}
            Some(TrayNodeStatus::Online) => {
                self.offline_since = None;
                self.offline_told = false;
                return None;
            }
            _ => {
                self.offline_since = None;
                return None;
            }
        }
        let since = *self.offline_since.get_or_insert(now);
        let due = now.saturating_duration_since(since) >= OFFLINE_NOTICE_AFTER;
        if !due || self.offline_told || !has_other_members(snap) {
            return None;
        }
        self.offline_told = true;
        let minutes = OFFLINE_NOTICE_AFTER.as_secs() / 60;
        Some(Notice::with_body(OFFLINE_TITLE, offline_body(minutes)))
    }

    fn observe_version(&mut self, snap: &TraySnapshot) -> Option<Notice> {
        let own = snap.node.as_ref()?.version.as_deref()?;
        let newest = newest_version(snap.peers.iter().flatten().map(|p| p.version.as_deref()))?;
        if compare_versions(&newest, own) != Some(1) || !self.told_versions.insert(newest.clone()) {
            return None;
        }
        Some(Notice::with_body(UPDATE_TITLE, update_body(&newest)))
    }
}

/// Whether the network has a member other than this node; alone, the node has no one to lose.
fn has_other_members(snap: &TraySnapshot) -> bool {
    snap.peers.iter().flatten().any(|p| !p.is_self)
}

/// `1.2.3` (an optional leading `v`) as numbers; `None` for anything that is not dotted digits.
fn parse_version(raw: &str) -> Option<Vec<u64>> {
    let text = raw.trim();
    let text = text.strip_prefix('v').unwrap_or(text);
    let dotted = !text.is_empty()
        && text
            .split('.')
            .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()));
    if !dotted {
        return None;
    }
    text.split('.').map(|p| p.parse().ok()).collect()
}

/// `Some(1)` when `a` is newer than `b`, `Some(-1)` when older, `Some(0)` when equal; `None` when either is not a version.
pub(super) fn compare_versions(a: &str, b: &str) -> Option<i8> {
    let (pa, pb) = (parse_version(a)?, parse_version(b)?);
    let len = pa.len().max(pb.len());
    let at = |v: &Vec<u64>, i: usize| v.get(i).copied().unwrap_or(0);
    let order = (0..len)
        .map(|i| at(&pa, i).cmp(&at(&pb, i)))
        .find(|o| o.is_ne());
    Some(order.map_or(0, |o| o as i8))
}

/// The newest valid version of the candidates, without a leading `v`.
fn newest_version<'a>(candidates: impl Iterator<Item = Option<&'a str>>) -> Option<String> {
    let valid = candidates
        .flatten()
        .filter(|v| parse_version(v).is_some())
        .map(|v| v.trim().trim_start_matches('v').to_string());
    valid.fold(None, |best: Option<String>, v| match best {
        Some(b) if compare_versions(&v, &b) != Some(1) => Some(b),
        _ => Some(v),
    })
}

#[cfg(test)]
#[path = "poller_events_tests.rs"]
mod tests;
