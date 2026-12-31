//! The writes of the freezes after a node lost the admin role: the node left, a node of an older
//! version took the role, or the grant became void.
//!
//! What it does: `confirm` (the pass of the watcher) writes the steps of `freeze_plan`;
//! `after_action` writes at once what a record of another node names. A write after a pass waits
//! for `SETTLE` and for a reconciliation, so that late records can arrive first.
//! What it doesn't do: no choice of the steps of a pass (`freeze_plan`), no freeze before a
//! removal (`freeze_write`), no choice of the freezes in force (`managed`), no timer (`watch`).

use std::time::Instant;

use crate::clock::unix_micros;
use crate::node::output::say;
use crate::transport::net::{NetResult, PeerId};

use super::freeze::freeze_key;
pub(super) use super::freeze_plan::Waits;
#[cfg(test)]
pub(super) use super::freeze_plan::SETTLE;
use super::freeze_plan::{missing, plan, Step};
use super::freeze_write::{own_records, revoke_and_freeze, write_logged, OwnRecords};
use super::runtime::Access;
use super::tally::Ledger;
use super::view::Verdicts;

/// Whether this node is the creator, an admin of an open network.
fn may_write(a: &Access, l: &Ledger) -> bool {
    a.me == a.root && l.is_admin(&a.me) && l.closed.is_none()
}

async fn write_step(a: &Access, l: &Ledger, step: &Step) -> NetResult<()> {
    match step {
        Step::Withdraw(p) => a.shared.del_own(&freeze_key(p, 0)).await,
        Step::Freeze(f) => write_logged(a, l, f).await,
        Step::FreezeAndRevoke(f) => revoke_and_freeze(a, l, f).await,
    }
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
    let steps = taken_by(before, after, &own, a.me);
    if steps.is_empty() {
        return Ok(());
    }
    run(a, after, &steps).await?;
    a.refresh().await?;
    Ok(())
}

/// The freezes that an action makes due at once. A cause of its own waits for a pass: before the
/// removal of a former admin `freeze_first` writes it.
/// A failure leaves the action done: a pass writes the freeze later.
pub(super) async fn after_action(a: &Access, before: &Verdicts, after: &Verdicts) {
    if !may_write(a, &after.ledger) {
        return;
    }
    if let Err(e) = write_after(a, &before.ledger, &after.ledger).await {
        say("access", format!("freeze write failed: {e}"));
    }
}
