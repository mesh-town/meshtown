//! What a pass of the creator writes about the freezes: the pure part.
//!
//! What it does: picks from the verdicts and the own records what is missing, what needs a cause of
//! its own and what is idle, and keeps the wait of each node.
//! What it doesn't do: no write and no read (`freeze_confirm`), no timer (`watch`).

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use crate::transport::net::PeerId;

use super::freeze::{encode_parts, Freeze};
use super::freeze_write::{in_effect, OwnRecords};
use super::record::{AclKind, RECORD_TIME_END_MICROS};
use super::tally::{How, Ledger};

/// How long a node must be seen with something missing before the pass writes its freeze.
pub(super) const SETTLE: Duration = Duration::from_secs(600);

#[derive(Debug)]
struct Wait {
    since: Instant,
    synced: bool,
}

/// The nodes that the pass saw with something to write or to withdraw.
#[derive(Debug, Default)]
pub(super) struct Waits(BTreeMap<PeerId, Wait>);

impl Waits {
    /// A reconciliation with `peer` succeeded after these nodes were seen. It does not count for
    /// `peer` itself: a node can hold back the records about itself.
    pub(super) fn note_sync(&mut self, peer: PeerId) {
        let others = self.0.iter_mut().filter(|(p, _)| **p != peer);
        others.for_each(|(_, w)| w.synced = true);
    }

    fn see(&mut self, seen: &BTreeSet<PeerId>, now: Instant) {
        self.0.retain(|p, _| seen.contains(p));
        for p in seen {
            let new = Wait {
                since: now,
                synced: false,
            };
            self.0.entry(*p).or_insert(new);
        }
    }

    /// Whether the node is noted, and if so whether a reconciliation came after that.
    #[cfg(test)]
    pub(super) fn state(&self, p: &PeerId) -> Option<bool> {
        self.0.get(p).map(|w| w.synced)
    }

    #[cfg(test)]
    pub(super) fn add(&mut self, p: PeerId, now: Instant) {
        self.see(&BTreeSet::from([p]), now);
    }

    fn synced(&self, p: &PeerId) -> bool {
        self.0.get(p).is_some_and(|w| w.synced)
    }

    fn ripe(&self, p: &PeerId, now: Instant) -> bool {
        let old = |w: &Wait| now.saturating_duration_since(w.since) >= SETTLE;
        self.0.get(p).is_some_and(|w| w.synced && old(w))
    }
}

/// One write of the creator.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Step {
    Withdraw(PeerId),
    Freeze(Freeze),
    /// A freeze that the own revocation puts in force: the revocation is written first.
    FreezeAndRevoke(Freeze),
}

/// Why a former admin needs a freeze.
enum Cause {
    /// The author and the time of the removal that took the role and keeps the node off the list.
    Named(PeerId, u64),
    /// Every other loss: the cause can become void, so the creator needs a removal of its own.
    Own,
}

/// Whether the node can need a new freeze at all.
fn may_need(l: &Ledger, root: PeerId, p: PeerId) -> bool {
    p != root && !l.is_admin(&p) && !l.standing.frozen.contains_key(&p)
}

/// The author of the removal by vote that keeps the node off the list and took the role itself.
fn by_vote(l: &Ledger, p: PeerId) -> Option<PeerId> {
    let e = l.excluded.get(&p).filter(|e| e.how == How::Votes)?;
    let took = l.standing.lost.get(&p) == Some(&(e.by, e.at_micros));
    took.then_some(e.by)
}

fn cause(l: &Ledger, root: PeerId, p: PeerId) -> Option<Cause> {
    if !may_need(l, root, p) {
        return None;
    }
    let named = |at| by_vote(l, p).map_or(Cause::Own, |by| Cause::Named(by, at));
    match l.standing.lost.get(&p) {
        Some(&(_, at)) => Some(named(at)),
        None => l.standing.hidden.contains(&p).then_some(Cause::Own),
    }
}

/// The freeze that an action writes at once: it names the record of another node that took the role.
/// A later pass can replace it with a cause of its own. `None` for a role that the node gave up.
pub(super) fn taken(l: &Ledger, own: &OwnRecords, me: PeerId, p: PeerId) -> Option<Freeze> {
    if !may_need(l, me, p) {
        return None;
    }
    let &(by, at) = l.standing.lost.get(&p)?;
    let given_up = by == p && l.how_excluded(&p) != Some(How::Left);
    let want = freeze_of(l, me, p, by, at);
    let said = own.freezes.get(&p).is_some_and(|m| same(l, &want, m));
    (!given_up && !said).then_some(want)
}

fn freeze_of(l: &Ledger, me: PeerId, p: PeerId, by: PeerId, at_micros: u64) -> Freeze {
    let decisions = l.standing.decisions.get(&p);
    Freeze {
        author: me,
        subject: p,
        by,
        at_micros,
        items: decisions.cloned().unwrap_or_default(),
    }
}

/// Whether the two freezes give the same records.
fn same(l: &Ledger, a: &Freeze, b: &Freeze) -> bool {
    let parts = |f: &Freeze| encode_parts(f, |d| in_effect(l, f.subject, d)).parts;
    parts(a) == parts(b)
}

/// The time of the own revocation. When another node took the role, it is the time of that loss: a
/// later grant of another admin still counts. A loss dated ahead is not copied: the time is not
/// after now, the grant of the role and the last record of the node. Otherwise it is not before
/// anything that the node wrote or got.
fn own_time(l: &Ledger, me: PeerId, p: PeerId, now: u64) -> u64 {
    match l.standing.lost.get(&p) {
        Some(&(by, at)) if by != p => at.min(latest_copy(l, p, now)),
        _ => after_all(l, me, p, now),
    }
}

/// The latest time that a copy of the loss of another node gets.
fn latest_copy(l: &Ledger, p: PeerId, now: u64) -> u64 {
    let since = l.standing.admin_since.get(&p).copied().unwrap_or(0);
    let decided = l.standing.decided.get(&p);
    let after = decided.map_or(0, |t| t.saturating_add(1));
    now.max(since).max(after).min(RECORD_TIME_END_MICROS - 1)
}

fn after_all(l: &Ledger, me: PeerId, p: PeerId, now: u64) -> u64 {
    let standing = &l.standing;
    let decisions = standing.decisions.get(&p).into_iter().flatten();
    let times = [&standing.latest, &standing.decided].map(|m| m.get(&p).copied());
    let last = decisions
        .map(|d| d.ts_micros)
        .chain(times.into_iter().flatten())
        .max();
    let after = last.map_or(0, |t| t.saturating_add(1));
    let floor = standing.floor(me, AclKind::Revoke, p);
    let at = now.max(floor).max(after);
    at.min(RECORD_TIME_END_MICROS - 1)
}

/// The step that gives the node its missing freeze; `None` when the own freeze says it already.
fn missing(l: &Ledger, own: &OwnRecords, me: PeerId, p: PeerId, now: u64) -> Option<Step> {
    let mine = own.freezes.get(&p);
    match cause(l, me, p)? {
        Cause::Named(by, at) => {
            let want = freeze_of(l, me, p, by, at);
            let said = mine.is_some_and(|m| same(l, &want, m));
            (!said).then_some(Step::Freeze(want))
        }
        Cause::Own => {
            let revoked = own.revoked.get(&p);
            let since = l.standing.admin_since.get(&p);
            let holds = |m: &Freeze| {
                let want = freeze_of(l, me, p, me, m.at_micros);
                // A role that came after the freeze voids it, so it says nothing.
                let current = since.is_none_or(|at| *at <= m.at_micros);
                current && same(l, &want, m) && revoked.is_some_and(|at| *at >= m.at_micros)
            };
            let want = || freeze_of(l, me, p, me, own_time(l, me, p, now));
            (!mine.is_some_and(holds)).then(|| Step::FreezeAndRevoke(want()))
        }
    }
}

/// The freeze with a cause of its own for the node `p`; `None` when the own freeze in force and the
/// own revocation say it already.
pub(super) fn own_cause(
    l: &Ledger,
    own: &OwnRecords,
    me: PeerId,
    p: PeerId,
    now: u64,
) -> Option<Freeze> {
    let revoked = own.revoked.get(&p);
    let mine = l.standing.frozen.get(&p).filter(|m| m.by == me);
    let said = mine.is_some_and(|m| revoked.is_some_and(|at| *at >= m.at_micros));
    (!said).then(|| freeze_of(l, me, p, me, own_time(l, me, p, now)))
}

/// Whether the freeze that names `by` does not rest on the vote that took the role and keeps the
/// node off the list. Its cause can then become void.
fn lost_apart(l: &Ledger, p: PeerId, by: PeerId) -> bool {
    by_vote(l, p) != Some(by)
}

/// The freezes in force whose cause can become void: each gets a cause of its own.
fn borrowed(l: &Ledger, own: &OwnRecords, me: PeerId, now: u64) -> BTreeMap<PeerId, Step> {
    let held = l.standing.frozen.iter();
    let apart = held.filter(|(p, f)| lost_apart(l, **p, f.by));
    let step = |p: PeerId| Some((p, Step::FreezeAndRevoke(own_cause(l, own, me, p, now)?)));
    apart.filter_map(|(p, _)| step(*p)).collect()
}

/// The former admins without a freeze that says why they lost the role.
fn all_missing(l: &Ledger, own: &OwnRecords, me: PeerId, now: u64) -> BTreeMap<PeerId, Step> {
    let former = l.standing.lost.keys().chain(&l.standing.hidden);
    let step = |p: &PeerId| Some((*p, missing(l, own, me, *p, now)?));
    former.filter_map(step).collect()
}

/// The own freezes that are not in force and do not say what is missing.
fn all_idle(l: &Ledger, own: &OwnRecords, me: PeerId) -> BTreeSet<PeerId> {
    let said = |p: &PeerId| cause(l, me, *p).is_some() && missing(l, own, me, *p, 0).is_none();
    let held = &l.standing.frozen;
    let out = own.freezes.keys().filter(|p| !held.contains_key(p));
    out.filter(|p| !said(p)).copied().collect()
}

/// The steps of one pass. `micros` is the time of a new revocation.
pub(super) fn plan(
    l: &Ledger,
    own: &OwnRecords,
    me: PeerId,
    waits: &mut Waits,
    now: Instant,
    micros: u64,
) -> Vec<Step> {
    let mut wanted = all_missing(l, own, me, micros);
    wanted.extend(borrowed(l, own, me, micros));
    let idle = all_idle(l, own, me);
    let seen = wanted.keys().chain(&idle).copied().collect();
    waits.see(&seen, now);
    wanted.retain(|p, _| waits.ripe(p, now));
    let withdrawn = idle.iter().filter(|p| !wanted.contains_key(p));
    let mut steps: Vec<Step> = withdrawn
        .filter(|p| waits.synced(p))
        .map(|p| Step::Withdraw(*p))
        .collect();
    // The next write of this node waits again, whatever happens to this one.
    wanted.keys().for_each(|p| {
        waits.0.remove(p);
    });
    steps.extend(wanted.into_values());
    steps
}
