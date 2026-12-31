//! The removals that stand on an own admission or grant of a node: before the node writes such a
//! record again, it writes these removals under its own name, with their old times.
//!
//! What it does: `keep_removals` compares the list now with the list after the new record and writes
//! a copy of each removal that the new record would cancel. The creator also moves the freeze that
//! names such a removal. `rewrite_keeping` does this and then writes the record.
//! What it doesn't do: it keeps no admissions and no grants of the node, and no removal that the node
//! took back. No new record format, and no change of the tally.

use crate::clock::unix_micros;
use crate::transport::net::{NetResult, PeerId, Replica, ReplicaEntry};

use super::authority::Power;
use super::freeze::Freeze;
use super::freeze_write::write_freeze;
use super::record::{self, tally_input, AclKind, AclValue, Via, ACL_PREFIX};
use super::record::{key_for, RECORD_TIME_END_MICROS};
use super::runtime::Access;
use super::tally::{tally, Exclusion, How, Ledger, TallyInput};

/// Each round can find removals that the copies of the round before brought to light.
const ROUNDS: usize = 8;

/// A removal that the list counts now.
struct Removal {
    kind: AclKind,
    subject: PeerId,
    by: PeerId,
    at_micros: u64,
    note: String,
}

/// Writes the own record `v` after the removals that it would cancel. `Ok(false)` — nothing more is
/// written: a removal cannot be kept, or the record cannot get a counted time.
pub(super) async fn rewrite_keeping(a: &Access, v: &AclValue, not_before: u64) -> NetResult<bool> {
    if !keep_removals(&*a.shared, a.root, v.kind, v.subject, not_before).await? {
        return Ok(false);
    }
    record::rewrite_after(&*a.shared, v, not_before).await
}

/// Writes copies of the removals that a new own record of `kind` about `subject`, not earlier than
/// `not_before`, would cancel. `kind` is `Admit` or `Grant`; without an own record of it there is
/// nothing to keep. `Ok(false)` — a removal cannot be kept, so the record must not be written.
pub async fn keep_removals(
    r: &dyn Replica,
    root: PeerId,
    kind: AclKind,
    subject: PeerId,
    not_before: u64,
) -> NetResult<bool> {
    for _ in 0..ROUNDS {
        let entries = r.scan(ACL_PREFIX).await?;
        let (input, _) = tally_input(root, r.me(), &entries);
        let now = unix_micros().max(not_before);
        let Some(next) = rewritten(&input, kind, subject, now) else {
            return Ok(true);
        };
        let before = tally(&input);
        let lost = cancelled(&before, &tally(&next), r.me(), subject);
        if lost.is_empty() {
            return Ok(true);
        }
        if !keep(r, root, &before, &entries, &lost).await? {
            return Ok(false);
        }
    }
    Ok(false)
}

fn is_kind(power: Power, kind: AclKind) -> bool {
    match kind {
        AclKind::Admit => matches!(power, Power::Admit(_)),
        AclKind::Grant => power == Power::Grant,
        _ => false,
    }
}

/// The input with the own record written again at `now` or later; `None` — there is no own record.
fn rewritten(input: &TallyInput, kind: AclKind, subject: PeerId, now: u64) -> Option<TallyInput> {
    let me = input.me;
    let mut next = input.clone();
    let mut own = next.powers.iter_mut();
    let record = own.find(|p| p.author == me && p.subject == subject && is_kind(p.power, kind))?;
    record.ts_micros = now.max(record.ts_micros.saturating_add(1));
    if kind == AclKind::Admit {
        record.power = Power::Admit(Via::None);
    }
    Some(next)
}

/// The removals that `before` counts and `after` does not count, or counts later. A later removal by
/// `me` is not one of them: an own record cannot move back.
fn cancelled(before: &Ledger, after: &Ledger, me: PeerId, rewritten: PeerId) -> Vec<Removal> {
    let exclusions = before
        .excluded
        .iter()
        .filter(|(s, old)| old.how == How::Votes && exclusion_undone(after, me, **s, old))
        .map(|(s, old)| Removal {
            kind: AclKind::Exclude,
            subject: *s,
            by: old.by,
            at_micros: old.at_micros,
            note: old.reason.clone().unwrap_or_default(),
        });
    let revocations = before
        .standing
        .lost
        .iter()
        .filter(|(s, lost)| revocation_undone(before, after, me, **s, **lost))
        .map(|(s, (by, at))| Removal {
            kind: AclKind::Revoke,
            subject: *s,
            by: *by,
            at_micros: *at,
            note: String::new(),
        });
    let all = exclusions.chain(revocations);
    all.filter(|x| x.subject != rewritten).collect()
}

fn exclusion_undone(after: &Ledger, me: PeerId, s: PeerId, old: &Exclusion) -> bool {
    match after.excluded.get(&s) {
        None => after.is_member(&s),
        Some(new) => new.at_micros > old.at_micros && new.by != me,
    }
}

/// A node that gave the role up, or lost it by its exclusion, is not a case of its own.
fn revocation_undone(
    before: &Ledger,
    after: &Ledger,
    me: PeerId,
    s: PeerId,
    (by, at): (PeerId, u64),
) -> bool {
    let excluded = before.excluded.get(&s);
    if by == s || excluded.is_some_and(|e| (e.by, e.at_micros) == (by, at)) {
        return false;
    }
    let later = after.standing.lost.get(&s);
    after.is_admin(&s) || later.is_some_and(|(b, t)| *t > at && *b != me)
}

/// The time of the copy: the time of the removal, but counted for an admin of today and later than
/// the own record under the same key, a tombstone too.
fn copy_time(before: &Ledger, me: PeerId, entries: &[ReplicaEntry], x: &Removal) -> u64 {
    let key = key_for(x.kind, &x.subject);
    let own = entries.iter().find(|e| e.author == me && e.key == key);
    let after_own = own.map_or(0, |e| e.ts_micros.saturating_add(1));
    let floor = before.standing.first_floor(me, x.kind, x.subject);
    x.at_micros.max(floor).max(after_own)
}

/// Writes the copies; `Ok(false)` — one of them cannot get a counted time.
async fn keep(
    r: &dyn Replica,
    root: PeerId,
    before: &Ledger,
    entries: &[ReplicaEntry],
    lost: &[Removal],
) -> NetResult<bool> {
    for x in lost {
        let at = copy_time(before, r.me(), entries, x);
        if at >= RECORD_TIME_END_MICROS {
            return Ok(false);
        }
        write_copy(r, x, at).await?;
        if r.me() == root {
            move_freeze(r, before, x, at).await?;
        }
    }
    Ok(true)
}

async fn write_copy(r: &dyn Replica, x: &Removal, at: u64) -> NetResult<()> {
    let value = AclValue {
        kind: x.kind,
        subject: x.subject,
        via: Via::None,
        made_unix: x.at_micros / 1_000_000,
        note: x.note.clone(),
    };
    record::rewrite_at(r, &value, at).await
}

/// The freeze of the removed node names the removal by its author. It now names the copy; without
/// this the freeze loses its cause, and the live records of the node count again.
async fn move_freeze(r: &dyn Replica, before: &Ledger, x: &Removal, at: u64) -> NetResult<()> {
    let frozen = before.standing.frozen.get(&x.subject);
    let Some(old) = frozen.filter(|f| f.by == x.by) else {
        return Ok(());
    };
    let freeze = Freeze {
        by: r.me(),
        at_micros: at,
        ..old.clone()
    };
    write_freeze(r, &freeze, before).await
}
