//! The members and the admins that the list had before the action and has no more: my copies of the
//! records that made them such, and new records where a copy is not enough.

use std::collections::BTreeSet;

use crate::transport::net::PeerId;

use super::super::record::AclKind;
use super::super::tally::Ledger;
use super::input::Key;
use super::plan::{Plan, Planned};

impl Plan {
    /// The members and the admins before the action that `after` does not have.
    pub(super) fn missing(&self, after: &Ledger) -> Vec<Key> {
        let before = &self.before;
        let members = before.admitted.iter();
        let out = members.filter(|s| before.is_member(s) && !after.is_member(s));
        let demoted = before.admins.difference(&after.admins);
        let admissions = out.map(|s| (AclKind::Admit, *s));
        admissions
            .chain(demoted.map(|s| (AclKind::Grant, *s)))
            .collect()
    }

    /// The missing keys that another record can give back: not my own node, not the new record.
    fn to_add(&self, after: &Ledger) -> Vec<(Key, (PeerId, u64))> {
        let me = self.work.input.me;
        let mut keys = self.missing(after);
        keys.retain(|key| key.1 != me && *key != self.new);
        let sources = &self.before.standing.additions;
        let with_source = |key: Key| sources.get(&key).map(|source| (key, *source));
        keys.into_iter().filter_map(with_source).collect()
    }

    fn add(&mut self, key: Key, at_micros: u64, made_micros: u64) {
        let planned = Planned {
            at_micros,
            made_micros,
            note: String::new(),
            extra: false,
        };
        self.put(key, planned);
    }

    /// The copies to make now: the records of the missing keys that are no longer in force.
    fn void(&self, after: &Ledger) -> Vec<(Key, (PeerId, u64))> {
        let mut void = self.to_add(after);
        void.retain(|&((kind, s), (by, at))| {
            let in_force = after.standing.adding.get(&(by, kind, s)) == Some(&at);
            !in_force && self.work.live((kind, s)).is_none_or(|t| t < at)
        });
        void
    }

    /// Adds my copies, with the old time, of the records that are no longer in force. A record of
    /// mine that is not earlier already keeps one. A copy can give the author of another record its
    /// role back, so the records of an author that waits for its own copy come in a later round.
    pub(super) fn copy_additions(&mut self, after: &Ledger) -> bool {
        let void = self.void(after);
        let waiting: BTreeSet<PeerId> = void.iter().map(|((_, s), _)| *s).collect();
        let ready = void.iter().filter(|(_, (by, _))| !waiting.contains(by));
        let mut now: Vec<_> = ready.collect();
        if now.is_empty() {
            now = void.iter().collect();
        }
        for &&(key, (_, at)) in &now {
            let me = self.work.input.me;
            let floor = self.before.standing.first_floor(me, key.0, key.1);
            let time = at.max(floor).max(self.work.next_time(key));
            self.add(key, time, at);
        }
        !now.is_empty()
    }

    /// Adds my records, later than all records about the node, for what is still missing. A role
    /// goes only to a member.
    pub(super) fn restore(&mut self, after: &Ledger) -> bool {
        let mut added = false;
        for ((kind, s), (_, at)) in self.to_add(after) {
            if kind == AclKind::Grant && !after.is_member(&s) {
                continue;
            }
            let floor = after.standing.floor(self.work.input.me, kind, s);
            let time = floor.max(self.work.next_time((kind, s))).max(at);
            self.add((kind, s), time, at);
            added = true;
        }
        added
    }
}
