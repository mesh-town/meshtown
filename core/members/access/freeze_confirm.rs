//! The freezes that the creator writes after a node lost the admin role: the node left, a node of an
//! older version took the role, or the grant became void.
//!
//! What it does: `plan` picks from the verdicts and the own records what is missing and what is idle;
//! `confirm` (the pass of the watcher) and `after_action` write that. A write after a pass waits for
//! `SETTLE` and for a reconciliation, so that late records can arrive first.
//! What it doesn't do: no freeze before a removal (`freeze_write`), no choice of the freezes in force
//! (`managed`), no timer (`watch`).

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use crate::clock::unix_micros;
use crate::node::output::say;
use crate::transport::net::{NetResult, PeerId};

use super::actions_managed::record_of;
use super::freeze::{encode_parts, freeze_key, Freeze};
use super::freeze_write::{in_effect, own_records, write_freeze, OwnRecords};
use super::record::{self, AclKind, RECORD_TIME_END_MICROS};
use super::runtime::Access;
use super::tally::{How, Ledger};
use super::view::Verdicts;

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
    /// A reconciliation succeeded after these nodes were seen.
    pub(super) fn note_sync(&mut self) {
        self.0.values_mut().for_each(|w| w.synced = true);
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
    /// A freeze of a role that no record of another node took: the own revocation puts it in force.
    FreezeAndRevoke(Freeze),
}

/// Why a former admin needs a freeze.
enum Cause {
    /// Who took the role and when.
    Named(PeerId, u64),
    /// No record of another node holds the loss: the role can come back.
    Own,
}

fn cause(l: &Ledger, root: PeerId, p: PeerId) -> Option<Cause> {
    if p == root || l.is_admin(&p) || l.standing.frozen.contains_key(&p) {
        return None;
    }
    let given_up = |by: PeerId| by == p && l.how_excluded(&p) != Some(How::Left);
    match l.standing.lost.get(&p) {
        Some(&(by, _)) if given_up(by) => Some(Cause::Own),
        Some(&(by, at)) => Some(Cause::Named(by, at)),
        None => l.standing.hidden.contains(&p).then_some(Cause::Own),
    }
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

/// The time of the own revocation: not before anything that the node wrote or got.
fn own_time(l: &Ledger, me: PeerId, p: PeerId, now: u64) -> u64 {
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
            let holds = |m: &Freeze| {
                let want = freeze_of(l, me, p, me, m.at_micros);
                same(l, &want, m) && revoked.is_some_and(|at| *at >= m.at_micros)
            };
            let want = || freeze_of(l, me, p, me, own_time(l, me, p, now));
            (!mine.is_some_and(holds)).then(|| Step::FreezeAndRevoke(want()))
        }
    }
}

/// The freezes in force that name another remover, while the own record excludes the node too.
fn better(l: &Ledger, me: PeerId) -> Vec<Step> {
    let named = l.standing.frozen.iter().filter(|(_, f)| f.by != me);
    let own = named.filter_map(|(p, _)| {
        let e = l.excluded.get(p)?;
        let mine = e.how == How::Votes && e.by == me;
        mine.then(|| Step::Freeze(freeze_of(l, me, *p, me, e.at_micros)))
    });
    own.collect()
}

/// Whether this node is the creator, an admin of an open network.
fn may_write(a: &Access, l: &Ledger) -> bool {
    a.me == a.root && l.is_admin(&a.me) && l.closed.is_none()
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
    steps.extend(better(l, me));
    steps
}

async fn write_step(a: &Access, l: &Ledger, step: &Step) -> NetResult<()> {
    match step {
        Step::Withdraw(p) => a.shared.del_own(&freeze_key(p, 0)).await,
        Step::Freeze(f) => write_logged(a, l, f).await,
        Step::FreezeAndRevoke(f) => {
            write_logged(a, l, f).await?;
            let revoke = record_of(AclKind::Revoke, f.subject);
            record::rewrite_after(&*a.shared, &revoke, f.at_micros).await?;
            Ok(())
        }
    }
}

async fn write_logged(a: &Access, l: &Ledger, f: &Freeze) -> NetResult<()> {
    write_freeze(a, f, l).await?;
    let who = f.subject.fmt_short();
    say("access", format!("freeze of {who} written"));
    Ok(())
}

/// Runs every step; the answer is the last failure.
async fn run(a: &Access, l: &Ledger, steps: &[Step]) -> NetResult<()> {
    let mut answer = Ok(());
    for step in steps {
        let done = write_step(a, l, step).await;
        answer = done.and(answer);
    }
    answer
}

/// The pass of the watcher over the verdicts `v`.
pub(super) async fn confirm(
    a: &Access,
    v: &Verdicts,
    waits: &mut Waits,
    now: Instant,
) -> NetResult<()> {
    if !may_write(a, &v.ledger) {
        *waits = Waits::default();
        return Ok(());
    }
    let own = own_records(a).await?;
    let steps = plan(&v.ledger, &own, a.me, waits, now, unix_micros());
    run(a, &v.ledger, &steps).await
}

/// The nodes that the action took the role or the freeze from, and whose removal another record names.
fn taken_by(before: &Ledger, after: &Ledger, own: &OwnRecords, me: PeerId) -> Vec<Step> {
    let had = |p: &PeerId| before.is_admin(p) || before.standing.frozen.contains_key(p);
    let former = after.standing.lost.keys().filter(|p| had(p));
    let steps = former.filter_map(|p| missing(after, own, me, *p, 0));
    steps.filter(|s| matches!(s, Step::Freeze(_))).collect()
}

async fn write_after(a: &Access, before: &Ledger, after: &Ledger) -> NetResult<()> {
    let own = own_records(a).await?;
    let mut steps = taken_by(before, after, &own, a.me);
    steps.extend(better(after, a.me));
    if steps.is_empty() {
        return Ok(());
    }
    run(a, after, &steps).await?;
    a.refresh().await?;
    Ok(())
}

/// The freezes that an action makes due at once. A role that the own revocation would keep away
/// waits for a pass, so that the take-back of the action can still give it back.
/// A failure leaves the action done: a pass writes the freeze later.
pub(super) async fn after_action(a: &Access, before: &Verdicts, after: &Verdicts) {
    if !may_write(a, &after.ledger) {
        return;
    }
    if let Err(e) = write_after(a, &before.ledger, &after.ledger).await {
        say("access", format!("freeze write failed: {e}"));
    }
}
