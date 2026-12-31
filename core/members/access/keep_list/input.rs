//! The tally input that the plan edits, and the times of my records in it.

use std::collections::BTreeMap;

use crate::transport::net::{PeerId, ReplicaEntry};

use super::super::authority::{Power, PowerIn};
use super::super::record::{key_for, AclKind, Via};
use super::super::tally::{TallyInput, VoteIn};

/// (kind, subject): the key of an own record.
pub(super) type Key = (AclKind, PeerId);

/// The input with my records as the plan has them.
pub(super) struct Edited {
    pub(super) input: TallyInput,
    /// The times of all my records, counted or not.
    written: BTreeMap<Vec<u8>, u64>,
}

/// Whether a record of `power` is under a key of `kind`.
fn of_kind(kind: AclKind, power: Power) -> bool {
    match kind {
        AclKind::Admit => matches!(power, Power::Admit(_)),
        AclKind::Grant => power == Power::Grant,
        AclKind::Revoke => power == Power::Revoke,
        AclKind::Exclude | AclKind::Close | AclKind::Block | AclKind::Boot => false,
    }
}

impl Edited {
    /// `input` is the tally input of `entries`.
    pub(super) fn new(input: TallyInput, entries: &[ReplicaEntry]) -> Edited {
        let own = entries.iter().filter(|e| e.author == input.me);
        Edited {
            written: own.map(|e| (e.key.clone(), e.ts_micros)).collect(),
            input,
        }
    }

    /// The time of my live record of the key.
    pub(super) fn live(&self, (kind, s): Key) -> Option<u64> {
        let me = self.input.me;
        match kind {
            AclKind::Exclude => {
                let mut votes = self.input.votes.iter();
                let vote = votes.find(|v| v.voter == me && v.subject == s);
                vote.map(|v| v.ts_micros)
            }
            AclKind::Admit | AclKind::Grant | AclKind::Revoke => {
                let mut powers = self.input.powers.iter();
                let record =
                    powers.find(|p| p.author == me && p.subject == s && of_kind(kind, p.power));
                record.map(|p| p.ts_micros)
            }
            AclKind::Close | AclKind::Block | AclKind::Boot => None,
        }
    }

    /// The earliest time that replaces my record of the key, a written one too.
    pub(super) fn next_time(&self, key: Key) -> u64 {
        let written = self.written.get(&key_for(key.0, &key.1)).copied();
        let last = self.live(key).max(written);
        last.map_or(0, |t| t.saturating_add(1))
    }

    /// Puts my record of the key into the input, in place of the one that is there.
    pub(super) fn put(&mut self, (kind, s): Key, at: u64, note: &str) {
        match kind {
            AclKind::Exclude => self.put_vote(s, at, note),
            AclKind::Admit => self.put_power((kind, s), Power::Admit(Via::None), at),
            AclKind::Grant => self.put_power((kind, s), Power::Grant, at),
            AclKind::Revoke => self.put_power((kind, s), Power::Revoke, at),
            AclKind::Close | AclKind::Block | AclKind::Boot => {}
        }
    }

    fn put_vote(&mut self, s: PeerId, at: u64, note: &str) {
        let me = self.input.me;
        let votes = &mut self.input.votes;
        votes.retain(|v| v.voter != me || v.subject != s);
        votes.push(VoteIn {
            voter: me,
            subject: s,
            ts_micros: at,
        });
        self.input.notes.insert((me, s), note.to_owned());
    }

    fn put_power(&mut self, (kind, s): Key, power: Power, at: u64) {
        let me = self.input.me;
        let powers = &mut self.input.powers;
        powers.retain(|p| p.author != me || p.subject != s || !of_kind(kind, p.power));
        powers.push(PowerIn {
            author: me,
            power,
            subject: s,
            ts_micros: at,
        });
    }

    /// Puts the new record into the input, with the time `now` or later than my record of the key.
    /// Gives that time. `None` — a record of another kind than an admission or a grant, without an
    /// own record.
    pub(super) fn write_new(&mut self, key: Key, now: u64) -> Option<u64> {
        let adds = matches!(key.0, AclKind::Admit | AclKind::Grant);
        if !adds && self.live(key).is_none() {
            return None;
        }
        let at = now.max(self.next_time(key));
        self.put(key, at, "");
        Some(at)
    }
}
