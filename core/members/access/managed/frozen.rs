//! Which freezes are in force. Pure functions.
//!
//! What it does: `choose` takes the freezes that the creator wrote; `violators` names those that the
//! result of a tally does not support. Freezes of other authors are not read.
//! What it doesn't do: no tally of records; that is `closure.rs`.

use std::collections::{BTreeMap, BTreeSet};

use crate::transport::net::PeerId;

use super::super::freeze::Freeze;
use super::super::tally::TallyInput;
use super::roles::Replay;

/// The freezes in force, by the former admin.
pub(super) type InForce<'a> = BTreeMap<PeerId, &'a Freeze>;

/// The freezes of the creator about other nodes, without those about the `dropped` nodes.
pub(super) fn choose<'a>(input: &'a TallyInput, dropped: &BTreeSet<PeerId>) -> InForce<'a> {
    let root = input.root;
    let taken =
        |f: &&Freeze| f.author == root && f.subject != root && !dropped.contains(&f.subject);
    let freezes = input.freezes.iter().filter(taken);
    freezes.map(|f| (f.subject, f)).collect()
}

type Rule = fn(&Freeze, &Replay) -> bool;

/// The frozen node is an admin, or got the role after the removal that the freeze names.
fn holds_role(f: &Freeze, replay: &Replay) -> bool {
    let since = replay.standing.admin_since.get(&f.subject);
    replay.admins.contains(&f.subject) || since.is_some_and(|at| *at > f.at_micros)
}

/// The removal that the freeze names is not in force.
fn unbound(f: &Freeze, replay: &Replay) -> bool {
    let last = replay.removals.get(&(f.by, f.subject));
    last.is_none_or(|at| *at < f.at_micros)
}

/// The nodes whose freezes to drop: of the first rule that any freeze breaks, those with the
/// earliest removal.
pub(super) fn violators(in_force: &InForce, replay: &Replay) -> BTreeSet<PeerId> {
    let rules: [Rule; 2] = [holds_role, unbound];
    let broken = |rule: Rule| -> Vec<&Freeze> {
        let all = in_force.values().copied();
        all.filter(|f| rule(f, replay)).collect()
    };
    let mut groups = rules.into_iter().map(broken);
    let group = groups.find(|g| !g.is_empty()).unwrap_or_default();
    let first = group.iter().map(|f| f.at_micros).min();
    let earliest = group.into_iter().filter(|f| Some(f.at_micros) == first);
    earliest.map(|f| f.subject).collect()
}
