//! One pass over the timeline of an administered network: who is a member, who is an admin,
//! who is excluded, whether the network is closed.
//!
//! What it does: replays the events in order. A record of power counts when its author is an
//! admin at that moment and the author's earlier records were not voided by an exclusion.
//! Exclusions pinned by the caller stand whoever wrote them.
//! What it doesn't do: no fixed point over the voided records; that is `closure.rs`.

use std::collections::{BTreeMap, BTreeSet};

use crate::transport::net::PeerId;

use super::super::floor::Standing;
use super::super::record::{AclKind, Via};
use super::super::tally::{Closed, Exclusion};
use super::events::{Act, Event, EventKey};

/// The state after a pass.
pub(super) struct Replay {
    pub(super) root: PeerId,
    /// Per node: records at or before this time are void.
    cutoff: BTreeMap<PeerId, u64>,
    committed: BTreeSet<EventKey>,
    pub(super) members: BTreeSet<PeerId>,
    pub(super) admins: BTreeSet<PeerId>,
    /// Everybody who was a member at some point.
    pub(super) admitted: BTreeSet<PeerId>,
    pub(super) excluded: BTreeMap<PeerId, Exclusion>,
    left: BTreeSet<PeerId>,
    /// Nodes that lost the admin role: who took it and when.
    pub(super) lost: BTreeMap<PeerId, (PeerId, u64)>,
    /// (author, subject) → the last time of a removal in force; a departure is a removal of itself.
    pub(super) removals: BTreeMap<(PeerId, PeerId), u64>,
    pub(super) closed: Option<Closed>,
    /// Exclusions that took effect in this pass.
    pub(super) counted: BTreeSet<EventKey>,
    /// The times of the records of this pass.
    pub(super) standing: Standing,
}

impl Replay {
    /// Replays `events` with the pinned exclusions `committed`.
    pub(super) fn run(events: &[Event], root: PeerId, committed: &BTreeSet<EventKey>) -> Replay {
        let mut cutoff: BTreeMap<PeerId, u64> = BTreeMap::new();
        for (ts, act, _, subject) in committed {
            if *act == Act::Exclude {
                let at = cutoff.entry(*subject).or_insert(0);
                *at = (*at).max(*ts);
            }
        }
        let start = BTreeSet::from([root]);
        let mut replay = Replay {
            root,
            cutoff,
            committed: committed.clone(),
            members: start.clone(),
            admins: start.clone(),
            admitted: start,
            excluded: BTreeMap::new(),
            left: BTreeSet::new(),
            lost: BTreeMap::new(),
            removals: BTreeMap::new(),
            closed: None,
            counted: BTreeSet::new(),
            standing: Standing::default(),
        };
        for e in events {
            replay.apply(e);
            if replay.closed.is_some() {
                break;
            }
        }
        replay
    }

    /// The author is an admin now and the record is not voided.
    fn fit(&self, e: &Event) -> bool {
        let cut = self.cutoff.get(&e.author).copied().unwrap_or(0);
        self.admins.contains(&e.author) && e.ts > cut
    }

    /// Whether the time of the record binds the records written later.
    fn binds(&self, e: &Event) -> bool {
        let ranked = !matches!(e.act, Act::Left | Act::Close);
        let real = e.via != Via::Witness && e.subject != self.root;
        ranked && real && (self.committed.contains(&e.key()) || self.fit(e))
    }

    /// The events come in time order, so the last insert is the latest time.
    fn note(&mut self, e: &Event) {
        if !self.binds(e) {
            return;
        }
        self.standing.latest.insert(e.subject, e.ts);
        self.standing.decided.insert(e.author, e.ts);
    }

    fn apply(&mut self, e: &Event) {
        self.note(e);
        self.note_removal(e);
        self.note_adding(e);
        match e.act {
            Act::Admit => self.admit(e),
            Act::Grant => self.grant(e),
            Act::Revoke => self.revoke(e),
            Act::Exclude => self.exclude(e),
            Act::Left => self.leave(e),
            Act::Close => self.close(e),
        }
    }

    fn note_removal(&mut self, e: &Event) {
        let removes = match e.act {
            Act::Left => true,
            Act::Revoke | Act::Exclude => self.committed.contains(&e.key()) || self.fit(e),
            Act::Admit | Act::Grant | Act::Close => false,
        };
        if removes {
            self.removals.insert((e.author, e.subject), e.ts);
            self.note_standing_removal(e);
        }
    }

    fn note_standing_removal(&mut self, e: &Event) {
        let kind = match e.act {
            Act::Exclude => AclKind::Exclude,
            Act::Revoke => AclKind::Revoke,
            Act::Admit | Act::Grant | Act::Left | Act::Close => return,
        };
        // A removal of the creator never takes effect.
        if e.subject == self.root {
            return;
        }
        let key = (e.author, kind, e.subject);
        self.standing.removals.insert(key, e.ts);
    }

    /// Records an admission or a grant in force, also one that changes nothing here.
    fn note_adding(&mut self, e: &Event) {
        let kind = match e.act {
            Act::Admit if e.via != Via::Witness && e.subject != e.author => AclKind::Admit,
            Act::Grant => AclKind::Grant,
            Act::Admit | Act::Revoke | Act::Exclude | Act::Left | Act::Close => return,
        };
        if self.fit(e) && e.subject != self.root {
            let key = (e.author, kind, e.subject);
            self.standing.adding.insert(key, e.ts);
        }
    }

    fn note_source(&mut self, kind: AclKind, e: &Event) {
        let source = (e.author, e.ts);
        self.standing.additions.insert((kind, e.subject), source);
    }

    /// Takes the admin role from `node`, if it has it.
    fn demote(&mut self, node: PeerId, by: PeerId, at: u64) {
        if self.admins.remove(&node) {
            self.lost.insert(node, (by, at));
        }
    }

    /// Applies departures after the whole timeline: they change nothing but their own nodes.
    pub(super) fn leave_late(&mut self, late: &[Event]) {
        for e in late {
            self.leave(e);
        }
    }

    fn admit(&mut self, e: &Event) {
        let out = e.subject == e.author || e.subject == self.root;
        if !self.fit(e) || e.via == Via::Witness || out {
            return;
        }
        if self.left.contains(&e.subject) || self.members.contains(&e.subject) {
            return;
        }
        self.members.insert(e.subject);
        self.admitted.insert(e.subject);
        self.excluded.remove(&e.subject);
        self.note_source(AclKind::Admit, e);
    }

    fn grant(&mut self, e: &Event) {
        let takes = self.fit(e) && self.members.contains(&e.subject);
        if takes && self.admins.insert(e.subject) {
            self.standing.admin_since.insert(e.subject, e.ts);
            self.note_source(AclKind::Grant, e);
        }
    }

    fn revoke(&mut self, e: &Event) {
        let last = self.admins.len() < 2;
        if self.fit(e) && self.admins.contains(&e.subject) && e.subject != self.root && !last {
            self.demote(e.subject, e.author, e.ts);
        }
    }

    fn exclude(&mut self, e: &Event) {
        let pinned = self.committed.contains(&e.key());
        if !(pinned || self.fit(e)) || e.subject == self.root || !self.members.contains(&e.subject)
        {
            return;
        }
        self.members.remove(&e.subject);
        self.demote(e.subject, e.author, e.ts);
        let how = Exclusion::removed(e.author, e.ts);
        self.excluded.insert(e.subject, how);
        self.counted.insert(e.key());
    }

    fn leave(&mut self, e: &Event) {
        self.left.insert(e.subject);
        self.members.remove(&e.subject);
        self.demote(e.subject, e.subject, e.ts);
        if self.admitted.contains(&e.subject) {
            let gone = Exclusion::left(e.subject, e.ts);
            self.excluded.entry(e.subject).or_insert(gone);
        }
    }

    fn close(&mut self, e: &Event) {
        if self.fit(e) {
            self.closed = Some(Closed {
                by: e.author,
                at_unix: e.ts / 1_000_000,
            });
        }
    }
}

#[cfg(test)]
#[path = "roles_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "roles_more_tests.rs"]
mod more_tests;

#[cfg(test)]
#[path = "standing_times_tests.rs"]
mod standing_times_tests;
