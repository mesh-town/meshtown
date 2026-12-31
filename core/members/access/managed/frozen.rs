//! Which freezes are in force. Pure functions.
//!
//! What it does: `choose` walks the grants from the creator and takes the freeze of each node that
//! an earlier node of the walk froze; `violators` names the chosen freezes that the result of a tally
//! does not support.
//! What it doesn't do: no tally of records; that is `closure.rs`.

use std::collections::{BTreeMap, BTreeSet};

use crate::transport::net::PeerId;

use super::super::authority::Power;
use super::super::freeze::Freeze;
use super::super::record::AclKind;
use super::super::tally::TallyInput;
use super::roles::Replay;

/// The freezes in force, by the former admin.
pub(super) type InForce<'a> = BTreeMap<PeerId, &'a Freeze>;

/// Freezes named by (author, former admin).
pub(super) type Pairs = BTreeSet<(PeerId, PeerId)>;

/// The grants and the freezes of the input by their author. One index serves all rounds of a tally.
pub(super) struct Index<'a> {
    root: PeerId,
    grants: BTreeMap<PeerId, Vec<(u64, PeerId)>>,
    freezes: BTreeMap<PeerId, Vec<&'a Freeze>>,
}

impl<'a> Index<'a> {
    pub(super) fn new(input: &'a TallyInput) -> Index<'a> {
        let mut index = Index {
            root: input.root,
            grants: BTreeMap::new(),
            freezes: BTreeMap::new(),
        };
        for p in input.powers.iter().filter(|p| p.power == Power::Grant) {
            let own = index.grants.entry(p.author).or_default();
            own.push((p.ts_micros, p.subject));
        }
        for f in &input.freezes {
            index.freezes.entry(f.author).or_default().push(f);
        }
        index
    }
}

/// The walk order: the count of grants from the creator, the time of the grant, the node.
type Step = (u32, u64, PeerId);

/// The freezes in force without the `dropped` ones. The grants of a frozen node come from its freeze,
/// and the freezes that it wrote are not read.
pub(super) fn choose<'a>(index: &Index<'a>, dropped: &Pairs) -> InForce<'a> {
    let mut chosen = InForce::new();
    let mut seen = BTreeSet::new();
    let mut queue: BTreeSet<Step> = BTreeSet::from([(0, 0, index.root)]);
    while let Some((depth, _, node)) = queue.pop_first() {
        if !seen.insert(node) {
            continue;
        }
        let frozen = chosen.get(&node).copied();
        let next = grants(index, node, frozen).into_iter();
        let open = next.filter(|(_, s)| !seen.contains(s));
        queue.extend(open.map(|(ts, s)| (depth + 1, ts, s)));
        if frozen.is_none() {
            take(&mut chosen, index, node, dropped, &seen);
        }
    }
    chosen
}

/// The time and the subject of each grant of `node`.
fn grants(index: &Index, node: PeerId, frozen: Option<&Freeze>) -> Vec<(u64, PeerId)> {
    match frozen {
        Some(freeze) => {
            let items = freeze.items.iter().filter(|d| d.kind == AclKind::Grant);
            items.map(|d| (d.ts_micros, d.subject)).collect()
        }
        None => index.grants.get(&node).cloned().unwrap_or_default(),
    }
}

/// Adds the freezes of `author`. A later removal replaces an earlier one; at equal times the freeze
/// of the earlier author of the walk stays.
fn take<'a>(
    chosen: &mut InForce<'a>,
    index: &Index<'a>,
    author: PeerId,
    dropped: &Pairs,
    seen: &BTreeSet<PeerId>,
) {
    // The walk already passed the creator and the author, so no freeze of them is taken.
    let usable =
        |f: &&&Freeze| !seen.contains(&f.subject) && !dropped.contains(&(author, f.subject));
    let own = index.freezes.get(&author).into_iter().flatten();
    for freeze in own.filter(usable) {
        let held = chosen.get(&freeze.subject);
        if held.is_none_or(|c| freeze.at_micros > c.at_micros) {
            chosen.insert(freeze.subject, freeze);
        }
    }
}

type Rule = fn(&Freeze, &Replay, PeerId) -> bool;

/// The frozen node is an admin, or got the role after the removal that the freeze names.
fn holds_role(f: &Freeze, replay: &Replay, _root: PeerId) -> bool {
    let since = replay.standing.admin_since.get(&f.subject);
    replay.admins.contains(&f.subject) || since.is_some_and(|at| *at > f.at_micros)
}

/// The removal that the freeze names is not in force.
fn unbound(f: &Freeze, replay: &Replay, _root: PeerId) -> bool {
    let last = replay.removals.get(&(f.by, f.subject));
    last.is_none_or(|at| *at < f.at_micros)
}

/// The author of the freeze is neither the creator nor an admin.
fn by_outsider(f: &Freeze, replay: &Replay, root: PeerId) -> bool {
    f.author != root && !replay.admins.contains(&f.author)
}

/// The freezes to drop: of the first rule that any freeze breaks, those with the earliest removal.
pub(super) fn violators(in_force: &InForce, replay: &Replay, root: PeerId) -> Pairs {
    let rules: [Rule; 3] = [holds_role, unbound, by_outsider];
    let broken = |rule: Rule| -> Vec<&Freeze> {
        let all = in_force.values().copied();
        all.filter(|f| rule(f, replay, root)).collect()
    };
    let mut groups = rules.into_iter().map(broken);
    let group = groups.find(|g| !g.is_empty()).unwrap_or_default();
    let first = group.iter().map(|f| f.at_micros).min();
    let earliest = group.into_iter().filter(|f| Some(f.at_micros) == first);
    earliest.map(|f| (f.author, f.subject)).collect()
}
