//! The freezes of the creator in the plan: a freeze whose cause the new record cancels moves to my
//! copy of the removal.

use crate::transport::net::PeerId;

use super::super::freeze::Freeze;
use super::super::record::AclKind;
use super::super::tally::Ledger;
use super::plan::Plan;

/// The kinds of a record that removes.
const REMOVALS: [AclKind; 2] = [AclKind::Exclude, AclKind::Revoke];

impl Plan {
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
        let mine = REMOVALS
            .iter()
            .filter_map(|k| removal(self.work.input.me, *k));
        let mine = mine.filter(|at| **at >= since);
        let items = f.items.iter().filter(|d| d.ts_micros <= f.at_micros);
        Some(Freeze {
            by: self.work.input.me,
            at_micros: *mine.min()?,
            items: items.cloned().collect(),
            ..f.clone()
        })
    }

    /// Only the creator writes freezes.
    pub(super) fn move_freezes(&mut self, after: &Ledger) -> bool {
        let me = self.work.input.me;
        if me != self.work.input.root {
            return false;
        }
        let in_force = self.before.standing.frozen.values();
        let moved: Vec<Freeze> = in_force
            .filter_map(|f| self.moved(f, after))
            .filter(|f| self.freezes.get(&f.subject) != Some(f))
            .collect();
        for freeze in &moved {
            let all = &mut self.work.input.freezes;
            all.retain(|f| f.author != me || f.subject != freeze.subject);
            all.push(freeze.clone());
            self.freezes.insert(freeze.subject, freeze.clone());
        }
        !moved.is_empty()
    }
}
