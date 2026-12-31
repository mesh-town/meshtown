//! The freeze record that the creator writes before it takes the role from a node or excludes it.
//!
//! What it does: `freeze_first` withdraws the own freezes that are not in force, writes the
//! decisions of the removed node, and gives the earliest time of the removal record.
//! What it doesn't do: no format (`freeze`), no choice of the freezes in force (`managed`), no
//! removal record (`actions`, `actions_managed`).

use std::collections::BTreeSet;

use crate::clock::unix_micros;
use crate::node::output::say;
use crate::transport::net::{NetResult, PeerId};

use super::freeze::{encode_parts, freeze_key, parse_freeze_key, Decision, Freeze, FREEZE_PREFIX};
use super::record::AclKind;
use super::runtime::Access;
use super::tally::Ledger;
use super::view::Verdicts;

/// Writes what must be written before the removal of `p` and returns the earliest time of the removal
/// record: not before `not_before` and not before the freeze. Only the creator writes freezes.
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
    if !v.ledger.standing.decisions.contains_key(&p) && !mine.contains(&p) {
        return Ok(not_before);
    }
    withdraw_idle(a, v, p, &mine).await?;
    let held = v.ledger.standing.frozen.get(&p);
    if held.is_some_and(|f| f.by == a.me) {
        return Ok(not_before);
    }
    let at = unix_micros().max(not_before);
    write_freeze(a, v, p, at).await?;
    Ok(at)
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

/// Withdraws the freezes of the other nodes that are not in force. Such a freeze can come back into
/// force when the removal of `p` voids a grant or a revocation.
async fn withdraw_idle(
    a: &Access,
    v: &Verdicts,
    p: PeerId,
    mine: &BTreeSet<PeerId>,
) -> NetResult<()> {
    let held = &v.ledger.standing.frozen;
    for s in mine.iter().filter(|s| **s != p && !held.contains_key(s)) {
        a.shared.del_own(&freeze_key(s, 0)).await?;
    }
    Ok(())
}

/// Writes the parts from the last to the first: a freeze counts only when its first part is there.
async fn write_freeze(a: &Access, v: &Verdicts, p: PeerId, at: u64) -> NetResult<()> {
    let decisions = v.ledger.standing.decisions.get(&p);
    let freeze = Freeze {
        author: a.me,
        subject: p,
        by: a.me,
        at_micros: at,
        items: decisions.cloned().unwrap_or_default(),
    };
    let encoded = encode_parts(&freeze, |d| in_effect(&v.ledger, p, d));
    let numbered: Vec<(u8, Vec<u8>)> = (0u8..).zip(encoded.parts).collect();
    for (part, value) in numbered.into_iter().rev() {
        // No time bound: the tally compares the entry time with nothing, and a bound far ahead
        // would make the next write of this key unreadable.
        a.shared
            .set_own(&freeze_key(&p, part), value.into())
            .await?;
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
