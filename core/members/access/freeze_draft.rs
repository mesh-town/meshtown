//! The list that the steps of the creator give, computed before they are written: a pure part.
//!
//! What it does: `Draft` applies each step to a copy of the tally input. It stops an own revocation
//! that would change who is a member or an admin, or whose time is too far ahead.
//! What it doesn't do: no read and no write (`freeze_write`), no choice of the steps (`freeze_plan`).

use std::collections::{BTreeMap, BTreeSet};

use crate::transport::net::{PeerId, ReplicaEntry};

use super::authority::{Power, PowerIn};
use super::freeze::Freeze;
use super::freeze_plan::{taken, Step};
use super::freeze_write::OwnRecords;
use super::record::{revoke_key, RECORD_TIME_END_MICROS};
use super::tally::{tally, How, Ledger, TallyInput};

/// How far after now a grant can be dated and the loss of the role still gives a time to copy.
const AHEAD_MICROS: u64 = 86_400 * 1_000_000;

/// The members and the admins.
type List = (BTreeSet<PeerId>, BTreeSet<PeerId>);

fn list_of(input: &TallyInput) -> List {
    let l = tally(input);
    let members = l.admitted.iter().filter(|p| l.is_member(p));
    (members.copied().collect(), l.admins.clone())
}

fn drop_freeze(input: &mut TallyInput, p: PeerId) {
    let me = input.me;
    input.freezes.retain(|f| f.author != me || f.subject != p);
}

fn put_freeze(input: &mut TallyInput, f: &Freeze) {
    drop_freeze(input, f.subject);
    input.freezes.push(f.clone());
}

/// Whether the own revocation of `p` has a time at or after the end of record time.
fn unread(input: &TallyInput, p: PeerId) -> bool {
    input.powers.iter().any(|w| {
        let mine = w.author == input.me && w.subject == p && w.power == Power::Revoke;
        mine && w.ts_micros >= RECORD_TIME_END_MICROS
    })
}

/// The input as it is after the steps that were allowed so far.
pub(super) struct Draft {
    input: TallyInput,
    /// The list before the first step.
    list: List,
    /// The times of all own records by key, the withdrawn ones too.
    written: BTreeMap<Vec<u8>, u64>,
    now: u64,
}

impl Draft {
    /// `input` is the tally input of `entries`.
    pub(super) fn new(input: TallyInput, entries: &[ReplicaEntry], now: u64) -> Draft {
        let own = entries.iter().filter(|e| e.author == input.me);
        Draft {
            list: list_of(&input),
            written: own.map(|e| (e.key.clone(), e.ts_micros)).collect(),
            input,
            now,
        }
    }

    /// The step to write in place of `step`: the step itself, a freeze that names the node which
    /// took the role, or nothing.
    pub(super) fn check(&mut self, l: &Ledger, own: &OwnRecords, step: Step) -> Option<Step> {
        let step = match self.refuses(l, &step) {
            Some(p) => Step::Freeze(taken(l, own, self.input.me, p)?),
            None => step,
        };
        self.input = self.with(&step);
        Some(step)
    }

    /// The node of a step that must not be written. The own revocation would get a time that the
    /// tally cannot read. Or another node took the role, and its grant is dated far ahead. Or
    /// another node took the role or the node left, and the revocation would change the list.
    fn refuses(&self, l: &Ledger, step: &Step) -> Option<PeerId> {
        let Step::FreezeAndRevoke(f) = step else {
            return None;
        };
        let p = f.subject;
        let next = self.with(step);
        let lost = l.standing.lost.get(&p);
        let other = lost.is_some_and(|(by, _)| *by != p);
        let left = lost.is_some() && l.how_excluded(&p) == Some(How::Left);
        let moves = (other || left) && list_of(&next) != self.list;
        let refused = unread(&next, p) || (other && self.ahead(l, p)) || moves;
        refused.then_some(p)
    }

    /// Whether the grant of the role of `p` is dated far ahead.
    fn ahead(&self, l: &Ledger, p: PeerId) -> bool {
        let since = l.standing.admin_since.get(&p);
        since.is_some_and(|at| *at > self.now.saturating_add(AHEAD_MICROS))
    }

    /// The input after the step.
    fn with(&self, step: &Step) -> TallyInput {
        let mut input = self.input.clone();
        match step {
            Step::Withdraw(p) => drop_freeze(&mut input, *p),
            Step::Freeze(f) => put_freeze(&mut input, f),
            Step::FreezeAndRevoke(f) => {
                self.put_revocation(&mut input, f);
                put_freeze(&mut input, f);
            }
        }
        input
    }

    /// The own revocation as `hold_revocation` leaves it: a live one that is not before the freeze
    /// stays; else it gets the time of the freeze, or a later one after a written record.
    fn put_revocation(&self, input: &mut TallyInput, f: &Freeze) {
        let me = input.me;
        let own =
            |p: &PowerIn| p.author == me && p.subject == f.subject && p.power == Power::Revoke;
        if input
            .powers
            .iter()
            .any(|p| own(p) && p.ts_micros >= f.at_micros)
        {
            return;
        }
        input.powers.retain(|p| !own(p));
        let written = self.written.get(&revoke_key(&f.subject));
        let after = written.map_or(0, |t| t.saturating_add(1));
        input.powers.push(PowerIn {
            author: me,
            power: Power::Revoke,
            subject: f.subject,
            ts_micros: f.at_micros.max(after),
        });
    }
}
