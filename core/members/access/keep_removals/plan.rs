//! The plan of the records, made on a copy of the tally input: no reads and no writes.
//!
//! Each round counts the input and adds what is still missing: a freeze that lost its cause, then the
//! copies of the lost removals, then the removals of the unwanted nodes.

use std::collections::BTreeMap;

use crate::transport::net::{PeerId, ReplicaEntry};

use super::super::authority::{Power, PowerIn};
use super::super::freeze::Freeze;
use super::super::record::{key_for, AclKind, RECORD_TIME_END_MICROS};
use super::super::tally::{tally, Ledger, TallyInput, VoteIn};

/// Each round can find removals that the records of the round before brought to light.
const ROUNDS: usize = 8;

/// The kinds of a record that removes.
const REMOVALS: [AclKind; 2] = [AclKind::Exclude, AclKind::Revoke];

/// (kind, subject): the key of an own record.
type Key = (AclKind, PeerId);

/// An own removal to write.
pub(super) struct Planned {
    pub(super) at_micros: u64,
    /// The time of the removal that it keeps.
    pub(super) made_micros: u64,
    pub(super) note: String,
    /// It removes an unwanted node; it goes first.
    pub(super) extra: bool,
}

pub(super) struct Plan {
    /// The list without the new record.
    pub(super) before: Ledger,
    pub(super) removals: BTreeMap<Key, Planned>,
    /// The freezes to write again, by the former admin.
    pub(super) freezes: BTreeMap<PeerId, Freeze>,
    /// The input with the new record and with the plan so far.
    input: TallyInput,
    /// The times of all my records, counted or not.
    written: BTreeMap<Vec<u8>, u64>,
    /// The node of the new record: the plan does not remove it.
    kept: PeerId,
    now: u64,
}

impl Plan {
    /// `None` — there is no own record of the key `new`, so nothing to keep.
    pub(super) fn new(
        mut input: TallyInput,
        entries: &[ReplicaEntry],
        new: Key,
        now: u64,
    ) -> Option<Plan> {
        let before = tally(&input);
        write_again(&mut input, new, now)?;
        let mine = entries.iter().filter(|e| e.author == input.me);
        Some(Plan {
            before,
            removals: BTreeMap::new(),
            freezes: BTreeMap::new(),
            written: mine.map(|e| (e.key.clone(), e.ts_micros)).collect(),
            kept: new.1,
            now,
            input,
        })
    }

    /// The complete plan; `None` — the list cannot be kept.
    pub(super) fn solve(mut self) -> Option<Plan> {
        for _ in 0..ROUNDS {
            if !self.round() {
                return self.counted().then_some(self);
            }
        }
        None
    }

    /// Whether the round changed the plan.
    fn round(&mut self) -> bool {
        let after = tally(&self.input);
        self.move_freezes(&after) || self.copy_lost(&after) || self.remove_unwanted(&after)
    }

    fn counted(&self) -> bool {
        let records = self.removals.values().map(|p| p.at_micros);
        let freezes = self.freezes.values().map(|f| f.at_micros);
        let mut times = records.chain(freezes).chain([self.now]);
        times.all(|t| t < RECORD_TIME_END_MICROS)
    }

    /// The time of my live record of the key.
    fn live(&self, (kind, s): Key) -> Option<u64> {
        let me = self.input.me;
        if kind == AclKind::Exclude {
            let mut votes = self.input.votes.iter();
            let vote = votes.find(|v| v.voter == me && v.subject == s);
            return vote.map(|v| v.ts_micros);
        }
        let mut powers = self.input.powers.iter();
        let record = powers.find(|p| p.author == me && p.subject == s && p.power == Power::Revoke);
        record.map(|p| p.ts_micros)
    }

    /// The earliest time that replaces my record of the key, a written one too.
    fn next_time(&self, key: Key) -> u64 {
        let written = self.written.get(&key_for(key.0, &key.1)).copied();
        let last = self.live(key).max(written);
        last.map_or(0, |t| t.saturating_add(1))
    }

    /// Puts my removal into the input and into the plan.
    fn put(&mut self, (kind, s): Key, planned: Planned) {
        let (me, at) = (self.input.me, planned.at_micros);
        if kind == AclKind::Exclude {
            let votes = &mut self.input.votes;
            votes.retain(|v| v.voter != me || v.subject != s);
            votes.push(VoteIn {
                voter: me,
                subject: s,
                ts_micros: at,
            });
            self.input.notes.insert((me, s), planned.note.clone());
        } else {
            let powers = &mut self.input.powers;
            powers.retain(|p| p.author != me || p.subject != s || p.power != Power::Revoke);
            powers.push(PowerIn {
                author: me,
                power: Power::Revoke,
                subject: s,
                ts_micros: at,
            });
        }
        self.removals.insert((kind, s), planned);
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
            let other = by != self.input.me && s != self.kept && self.before.admitted.contains(&s);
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
            if self.live(key).is_some_and(|t| t >= at) {
                continue;
            }
            let floor = self
                .before
                .standing
                .first_floor(self.input.me, key.0, key.1);
            let time = at.max(floor).max(self.next_time(key));
            // A later copy would remove a node that is back; `remove_unwanted` does the rest.
            if time > at && self.holds(key) {
                continue;
            }
            let note = self.input.notes.get(&(by, key.1));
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
        unwanted.remove(&self.kept);
        unwanted
    }

    fn remove_unwanted(&mut self, after: &Ledger) -> bool {
        let unwanted = self.unwanted(after);
        for (&s, &kind) in &unwanted {
            let floor = after.standing.floor(self.input.me, kind, s);
            let at = self.now.max(floor).max(self.next_time((kind, s)));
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

    /// Whether `ledger` counts the removal that the freeze names. A departure is not in
    /// `removals`: a freeze that names one has no cause here.
    fn holds_cause(f: &Freeze, ledger: &Ledger) -> bool {
        let removals = &ledger.standing.removals;
        let mut cause = REMOVALS
            .iter()
            .filter_map(|k| removals.get(&(f.by, *k, f.subject)));
        cause.any(|at| *at >= f.at_micros)
    }

    /// The freeze `f` with my removal as its cause, when the plan lost the cause and has my removal.
    fn moved(&self, f: &Freeze, after: &Ledger) -> Option<Freeze> {
        if !Self::holds_cause(f, &self.before) || Self::holds_cause(f, after) {
            return None;
        }
        let removal = |by: PeerId, kind| after.standing.removals.get(&(by, kind, f.subject));
        // An earlier removal of mine is before the last role: the tally would drop the freeze.
        let since = self.before.standing.admin_since.get(&f.subject);
        let since = since.copied().unwrap_or(0);
        let mine = REMOVALS.iter().filter_map(|k| removal(self.input.me, *k));
        let mine = mine.filter(|at| **at >= since);
        let items = f.items.iter().filter(|d| d.ts_micros <= f.at_micros);
        Some(Freeze {
            by: self.input.me,
            at_micros: *mine.min()?,
            items: items.cloned().collect(),
            ..f.clone()
        })
    }

    /// Only the creator writes freezes.
    fn move_freezes(&mut self, after: &Ledger) -> bool {
        let me = self.input.me;
        if me != self.input.root {
            return false;
        }
        let in_force = self.before.standing.frozen.values();
        let moved: Vec<Freeze> = in_force
            .filter_map(|f| self.moved(f, after))
            .filter(|f| self.freezes.get(&f.subject) != Some(f))
            .collect();
        for freeze in &moved {
            let all = &mut self.input.freezes;
            all.retain(|f| f.author != me || f.subject != freeze.subject);
            all.push(freeze.clone());
            self.freezes.insert(freeze.subject, freeze.clone());
        }
        !moved.is_empty()
    }
}

/// Gives the own record of `key` the time `now` or later; `None` — there is no own record.
fn write_again(input: &mut TallyInput, (kind, s): Key, now: u64) -> Option<()> {
    let me = input.me;
    let of_kind = |power: Power| match kind {
        AclKind::Admit => matches!(power, Power::Admit(_)),
        AclKind::Grant => power == Power::Grant,
        _ => false,
    };
    let mut own = input.powers.iter_mut();
    let record = own.find(|p| p.author == me && p.subject == s && of_kind(p.power))?;
    record.ts_micros = now.max(record.ts_micros.saturating_add(1));
    Some(())
}
