//! The freeze record that the creator writes before it takes the role from a node or excludes it.
//!
//! What it does: `freeze_first` withdraws the own whole freezes that are not in force, writes the
//! decisions of the removed node, and gives the earliest time of the removal record. For a node that
//! lost the role before, it writes the own revocation first. `write_freeze`
//! writes the parts of one freeze. `own_records` reads the own freezes and revocations.
//! What it doesn't do: no format (`freeze`), no choice of the freezes in force (`managed`), no
//! removal record (`actions`, `actions_managed`), no freeze after a removal (`freeze_confirm`,
//! `freeze_plan`).

use std::collections::{BTreeMap, BTreeSet};

use crate::clock::unix_micros;
use crate::node::output::say;
use crate::transport::net::{NetResult, PeerId, Replica, ReplicaEntry};

use super::actions_managed::record_of;
use super::authority::Power;
use super::freeze::{encode_parts, freeze_key, parse_freeze_key, Decision, Freeze, FREEZE_PREFIX};
use super::freeze_plan::own_cause;
use super::record::{self, revoke_key, tally_input, AclKind, ACL_PREFIX};
use super::runtime::Access;
use super::tally::Ledger;
use super::view::Verdicts;

/// The own whole freezes and the times of the own live revocations.
#[derive(Debug, Default)]
pub(super) struct OwnRecords {
    pub(super) freezes: BTreeMap<PeerId, Freeze>,
    pub(super) revoked: BTreeMap<PeerId, u64>,
}

pub(super) fn own_records_of(root: PeerId, me: PeerId, entries: &[ReplicaEntry]) -> OwnRecords {
    let (input, _) = tally_input(root, me, entries);
    let freezes = input.freezes.into_iter().filter(|f| f.author == me);
    let own = input.powers.iter().filter(|p| p.author == me);
    let revoked = own.filter(|p| p.power == Power::Revoke);
    OwnRecords {
        freezes: freezes.map(|f| (f.subject, f)).collect(),
        revoked: revoked.map(|p| (p.subject, p.ts_micros)).collect(),
    }
}

pub(super) async fn own_records(a: &Access) -> NetResult<OwnRecords> {
    let entries = a.shared.scan(ACL_PREFIX).await?;
    Ok(own_records_of(a.root, a.me, &entries))
}

/// Writes what must be written before the removal of `p` and returns the earliest time of the removal
/// record: not before `not_before`, and for a node with the role not before its freeze. The freeze
/// of a former admin holds by the own revocation, so it does not move the removal. Only the creator
/// writes freezes.
pub(super) async fn freeze_first(
    a: &Access,
    v: &Verdicts,
    p: PeerId,
    not_before: u64,
) -> NetResult<u64> {
    if a.me != a.root || p == a.me {
        return Ok(not_before);
    }
    let mine = own_freezes(a).await?;
    let held = v.ledger.standing.frozen.contains_key(&p);
    let had_role = v.ledger.standing.decisions.contains_key(&p) || held;
    if !had_role && !mine.contains(&p) {
        return Ok(not_before);
    }
    withdraw_idle(a, v, p).await?;
    let at = unix_micros().max(not_before);
    if had_role && !v.ledger.is_admin(&p) {
        former_first(a, &v.ledger, p, at).await?;
        return Ok(not_before);
    }
    let decisions = v.ledger.standing.decisions.get(&p);
    let freeze = Freeze {
        author: a.me,
        subject: p,
        by: a.me,
        at_micros: at,
        items: decisions.cloned().unwrap_or_default(),
    };
    write_freeze(&*a.shared, &freeze, &v.ledger).await?;
    Ok(at)
}

/// Gives a former admin a cause of its own before its removal: the take-back of the removal voids
/// what the removal brought, and this cause stays. The dates of the node do not move the removal:
/// it could put the removal at the end of record time. When another node took the role, the own
/// revocation has the time of that loss.
async fn former_first(a: &Access, l: &Ledger, p: PeerId, now: u64) -> NetResult<()> {
    let own = own_records(a).await?;
    match own_cause(l, &own, a.me, p, now) {
        Some(freeze) => revoke_and_freeze(a, l, &freeze).await,
        None => Ok(()),
    }
}

/// Writes the own revocation and then the freeze that it puts in force. The older freeze holds
/// until the new one is there.
pub(super) async fn revoke_and_freeze(a: &Access, l: &Ledger, f: &Freeze) -> NetResult<()> {
    hold_revocation(a, f.subject, f.at_micros).await?;
    write_logged(a, l, f).await
}

/// Leaves a live own revocation of `subject` that is not before `at`; without one, writes it with
/// exactly that time. A later take-back under the key moves the new record after itself.
async fn hold_revocation(a: &Access, subject: PeerId, at: u64) -> NetResult<()> {
    let revoke = record_of(AclKind::Revoke, subject);
    let old = a.shared.get(a.me, &revoke_key(&subject)).await?;
    match old.filter(|e| e.ts_micros >= at) {
        Some(e) if e.is_tombstone() => record::rewrite_after(&*a.shared, &revoke, at)
            .await
            .map(drop),
        Some(_) => Ok(()),
        None => record::rewrite_at(&*a.shared, &revoke, at).await,
    }
}

pub(super) async fn write_logged(a: &Access, l: &Ledger, f: &Freeze) -> NetResult<()> {
    write_freeze(&*a.shared, f, l).await?;
    let who = f.subject.fmt_short();
    say("access", format!("freeze of {who} written"));
    Ok(())
}

/// The nodes about which this node has a live first part of a freeze.
async fn own_freezes(a: &Access) -> NetResult<BTreeSet<PeerId>> {
    let entries = a.shared.scan(FREEZE_PREFIX).await?;
    let own = entries
        .iter()
        .filter(|e| e.author == a.me && !e.is_tombstone());
    let first = own.filter_map(|e| parse_freeze_key(&e.key).filter(|(_, part)| *part == 0));
    Ok(first.map(|(subject, _)| subject).collect())
}

/// Withdraws the whole freezes of the other nodes that are not in force. Such a freeze can come
/// back into force when the removal of `p` voids a grant or a revocation. A freeze with a part
/// missing here may be whole on the other nodes, so it stays.
async fn withdraw_idle(a: &Access, v: &Verdicts, p: PeerId) -> NetResult<()> {
    let held = &v.ledger.standing.frozen;
    let mine = own_records(a).await?.freezes;
    for s in mine.keys().filter(|s| **s != p && !held.contains_key(s)) {
        a.shared.del_own(&freeze_key(s, 0)).await?;
    }
    Ok(())
}

/// Writes the parts from the last to the first: a freeze counts only when its first part is there.
pub(super) async fn write_freeze(
    r: &dyn Replica,
    freeze: &Freeze,
    ledger: &Ledger,
) -> NetResult<()> {
    let p = freeze.subject;
    let encoded = encode_parts(freeze, |d| in_effect(ledger, p, d));
    let numbered: Vec<(u8, Vec<u8>)> = (0u8..).zip(encoded.parts).collect();
    for (part, value) in numbered.into_iter().rev() {
        // No time bound: the tally compares the entry time with nothing, and a bound far ahead
        // would make the next write of this key unreadable.
        r.set_own(&freeze_key(&p, part), value.into()).await?;
    }
    report_dropped(p, encoded.dropped);
    Ok(())
}

fn report_dropped(p: PeerId, dropped: usize) {
    if dropped > 0 {
        let who = p.fmt_short();
        say(
            "access",
            format!("freeze of {who}: {dropped} decisions did not fit"),
        );
    }
}

/// Whether the list shows now what the decision `d` of the node `p` asked for.
pub(super) fn in_effect(ledger: &Ledger, p: PeerId, d: &Decision) -> bool {
    let at = (p, d.ts_micros);
    let excluded = || ledger.excluded.get(&d.subject);
    match d.kind {
        AclKind::Admit => ledger.is_member(&d.subject),
        AclKind::Grant => ledger.is_admin(&d.subject),
        AclKind::Exclude => excluded().is_some_and(|e| (e.by, e.at_micros) == at),
        AclKind::Revoke => ledger.standing.lost.get(&d.subject) == Some(&at),
        AclKind::Close => true,
        AclKind::Block | AclKind::Boot => false,
    }
}
