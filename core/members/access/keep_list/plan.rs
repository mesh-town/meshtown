//! The plan of the records, made on a copy of the tally input: no reads and no writes.
//!
//! Each round counts the input and adds what is still missing: a freeze that lost its cause, then the
//! copies of the additions that are no longer in force, then the copies of the lost removals, then
//! new records for the missing members and admins, then the removals of the unwanted nodes.

use std::collections::BTreeMap;

use crate::transport::net::{PeerId, ReplicaEntry};

use super::super::freeze::Freeze;
use super::super::record::{AclKind, RECORD_TIME_END_MICROS};
use super::super::tally::{tally, Ledger, TallyInput};
use super::input::{Edited, Key};

/// Each round can find records that the records of the round before brought to light.
const ROUNDS: usize = 8;

/// An own record to write.
pub(super) struct Planned {
    pub(super) at_micros: u64,
    /// The time of the record that it keeps.
    pub(super) made_micros: u64,
    pub(super) note: String,
    /// It removes an unwanted node; it goes first.
    pub(super) extra: bool,
}

pub(super) struct Plan {
    /// The list without the new record.
    pub(super) before: Ledger,
    pub(super) records: BTreeMap<Key, Planned>,
    /// The freezes to write again, by the former admin.
    pub(super) freezes: BTreeMap<PeerId, Freeze>,
    /// The input with the new record and with the plan so far.
    pub(super) work: Edited,
    /// The key of the new record. The plan does not remove its node.
    pub(super) new: Key,
    /// The time of the new record in the plan.
    pub(super) new_at: u64,
    /// The new record moved after a later record. It moves one time only.
    pub(super) moved: bool,
    now: u64,
}

impl Plan {
    /// `None` — `new` is not an admission or a grant, and there is no own record of it, so there is
    /// nothing to keep.
    pub(super) fn new(
        input: TallyInput,
        entries: &[ReplicaEntry],
        new: Key,
        now: u64,
    ) -> Option<Plan> {
        let before = tally(&input);
        let mut work = Edited::new(input, entries);
        let new_at = work.write_new(new, now)?;
        Some(Plan {
            before,
            records: BTreeMap::new(),
            freezes: BTreeMap::new(),
            work,
            new,
            new_at,
            moved: false,
            now,
        })
    }

    /// The complete plan; `None` — the list cannot be kept.
    pub(super) fn solve(mut self) -> Option<Plan> {
        for _ in 0..ROUNDS {
            let after = tally(&self.work.input);
            if !self.round(&after) && !self.delay_new(&after) {
                let kept = self.counted() && self.missing(&after).is_empty() && self.got(&after);
                return kept.then_some(self);
            }
        }
        None
    }

    /// Whether the round changed the plan.
    fn round(&mut self, after: &Ledger) -> bool {
        self.move_freezes(after)
            || self.copy_additions(after)
            || self.copy_lost(after)
            || self.restore(after)
            || self.remove_unwanted(after)
    }

    /// The node does not have what the new record gives: a record about it that counts only now can
    /// be later than the new one. Moves the new record after it, one time: the new record itself is
    /// then the latest about its node. Whether it moved now.
    fn delay_new(&mut self, after: &Ledger) -> bool {
        if self.moved || self.got(after) {
            return false;
        }
        let (kind, s) = self.new;
        let floor = after.standing.floor(self.work.input.me, kind, s);
        let later = floor > self.new_at;
        if later {
            self.work.put(self.new, floor, "");
            self.new_at = floor;
            self.moved = true;
        }
        later
    }

    /// Whether the node of the new record has what the record gives.
    fn got(&self, after: &Ledger) -> bool {
        let (kind, s) = self.new;
        match kind {
            AclKind::Admit => after.is_member(&s),
            AclKind::Grant => after.is_admin(&s),
            AclKind::Revoke | AclKind::Exclude => true,
            AclKind::Close | AclKind::Block | AclKind::Boot => true,
        }
    }

    fn counted(&self) -> bool {
        let records = self.records.values().map(|p| p.at_micros);
        let freezes = self.freezes.values().map(|f| f.at_micros);
        let mut times = records.chain(freezes).chain([self.new_at]);
        times.all(|t| t < RECORD_TIME_END_MICROS)
    }

    /// Puts my record into the input and into the plan.
    pub(super) fn put(&mut self, key: Key, planned: Planned) {
        self.work.put(key, planned.at_micros, &planned.note);
        self.records.insert(key, planned);
    }

    /// The time from which the node of `key` is out now, or without its role.
    fn out_since(&self, (kind, s): Key) -> Option<u64> {
        if kind == AclKind::Exclude {
            return self.before.excluded.get(&s).map(|e| e.at_micros);
        }
        self.before.standing.lost.get(&s).map(|(_, at)| *at)
    }

    /// The removals of other nodes that `after` does not count at their time, one of each key: the
    /// first from the time at which the node is out now, else the latest.
    fn lost(&self, after: &Ledger) -> BTreeMap<Key, (u64, PeerId)> {
        let mut lost: BTreeMap<Key, Vec<(u64, PeerId)>> = BTreeMap::new();
        for (&(by, kind, s), &at) in &self.before.standing.removals {
            let other =
                by != self.work.input.me && s != self.new.1 && self.before.admitted.contains(&s);
            if other && after.standing.removals.get(&(by, kind, s)) != Some(&at) {
                lost.entry((kind, s)).or_default().push((at, by));
            }
        }
        let picked = lost.into_iter().filter_map(|(key, all)| {
            let since = self.out_since(key);
            let held = all.iter().filter(|(at, _)| since.is_some_and(|t| *at >= t));
            let pick = held.min().or_else(|| all.iter().max());
            pick.map(|p| (key, *p))
        });
        picked.collect()
    }

    /// Whether the node of `key` has now what the removal takes.
    fn holds(&self, (kind, s): Key) -> bool {
        let member = kind == AclKind::Exclude && self.before.is_member(&s);
        member || (kind == AclKind::Revoke && self.before.is_admin(&s))
    }

    /// Adds my copies of the lost removals. A record of mine that is not earlier already keeps one.
    fn copy_lost(&mut self, after: &Ledger) -> bool {
        let mut added = false;
        for (key, (at, by)) in self.lost(after) {
            if self.work.live(key).is_some_and(|t| t >= at) {
                continue;
            }
            let floor = self
                .before
                .standing
                .first_floor(self.work.input.me, key.0, key.1);
            let time = at.max(floor).max(self.work.next_time(key));
            // A later copy would remove a node that is back; `remove_unwanted` does the rest.
            if time > at && self.holds(key) {
                continue;
            }
            let note = self.work.input.notes.get(&(by, key.1));
            let note = note.filter(|_| key.0 == AclKind::Exclude);
            let planned = Planned {
                at_micros: time,
                made_micros: at,
                note: note.cloned().unwrap_or_default(),
                extra: false,
            };
            self.put(key, planned);
            added = true;
        }
        added
    }

    /// The members and admins of `after` that are not such now, with the record that removes each.
    fn unwanted(&self, after: &Ledger) -> BTreeMap<PeerId, AclKind> {
        let before = &self.before;
        let members = after.admitted.iter();
        let members = members.filter(|s| after.is_member(s) && !before.is_member(s));
        let admins = after.admins.difference(&before.admins);
        let mut unwanted: BTreeMap<PeerId, AclKind> =
            members.map(|s| (*s, AclKind::Exclude)).collect();
        for s in admins {
            unwanted.entry(*s).or_insert(AclKind::Revoke);
        }
        unwanted.remove(&self.new.1);
        unwanted
    }

    fn remove_unwanted(&mut self, after: &Ledger) -> bool {
        let unwanted = self.unwanted(after);
        for (&s, &kind) in &unwanted {
            let floor = after.standing.floor(self.work.input.me, kind, s);
            let at = self.now.max(floor).max(self.work.next_time((kind, s)));
            let planned = Planned {
                at_micros: at,
                made_micros: at,
                note: String::new(),
                extra: true,
            };
            self.put((kind, s), planned);
        }
        !unwanted.is_empty()
    }
}
