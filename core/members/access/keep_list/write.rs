//! Writes a complete plan of `plan`: first the removals of the unwanted nodes, then the copies of
//! removals, then the admissions and grants by time, then the freezes.

use crate::clock::unix_micros;
use crate::transport::net::{NetResult, PeerId, Replica};

use super::super::freeze_write::write_freeze;
use super::super::record::{self, tally_input, AclKind, AclValue, Via, ACL_PREFIX};
use super::super::runtime::Access;
use super::plan::{Plan, Planned};

/// Writes the own record `v` after the records that keep the list. `Ok(false)` — nothing is
/// written: the list cannot be kept, or the record cannot get a counted time.
pub(in super::super) async fn rewrite_keeping(
    a: &Access,
    v: &AclValue,
    not_before: u64,
) -> NetResult<bool> {
    let kept = keep_list(&*a.shared, a.root, v.kind, v.subject, not_before).await?;
    let Some(earliest) = kept else {
        return Ok(false);
    };
    record::rewrite_after(&*a.shared, v, earliest).await
}

/// Writes the records that keep the list when a new own record of `kind` about `subject`, not
/// earlier than `not_before`, is written. `kind` is `Admit` or `Grant`; for another kind without an
/// own record there is nothing to keep. `Ok(Some(earliest))` — write the new record not earlier
/// than `earliest`: `not_before`, or later when a record about `subject` that counts only with the
/// new one is later. `Ok(None)` — the list cannot be kept: nothing is written, and the record must
/// not be written.
pub async fn keep_list(
    r: &dyn Replica,
    root: PeerId,
    kind: AclKind,
    subject: PeerId,
    not_before: u64,
) -> NetResult<Option<u64>> {
    let entries = r.scan(ACL_PREFIX).await?;
    let (input, _) = tally_input(root, r.me(), &entries);
    let now = unix_micros().max(not_before);
    let Some(plan) = Plan::new(input, &entries, (kind, subject), now) else {
        return Ok(Some(not_before));
    };
    let first = plan.new_at;
    let Some(done) = plan.solve() else {
        return Ok(None);
    };
    write(r, &done).await?;
    let moved = done.new_at > first;
    Ok(Some(if moved { done.new_at } else { not_before }))
}

/// The place of a record in the order of writing: the removals of the unwanted nodes, the copies of
/// removals, then the admissions and grants together by time, an admission first. A copy can replace
/// an own record that an earlier record stands on, so the earlier one goes first.
fn place(kind: AclKind, p: &Planned) -> (u8, u64, AclKind) {
    let group = match kind {
        AclKind::Exclude | AclKind::Revoke if p.extra => 0,
        AclKind::Exclude | AclKind::Revoke => 1,
        AclKind::Admit | AclKind::Grant | AclKind::Close | AclKind::Block | AclKind::Boot => 2,
    };
    (group, p.at_micros, kind)
}

async fn write(r: &dyn Replica, plan: &Plan) -> NetResult<()> {
    let mut records: Vec<_> = plan.records.iter().collect();
    records.sort_by_key(|(key, p)| place(key.0, p));
    for (&(kind, subject), planned) in records {
        write_record(r, kind, subject, planned).await?;
    }
    for freeze in plan.freezes.values() {
        write_freeze(r, freeze, &plan.before).await?;
    }
    Ok(())
}

async fn write_record(
    r: &dyn Replica,
    kind: AclKind,
    subject: PeerId,
    p: &Planned,
) -> NetResult<()> {
    let value = AclValue {
        kind,
        subject,
        via: Via::None,
        made_unix: p.made_micros / 1_000_000,
        note: p.note.clone(),
    };
    record::rewrite_at(r, &value, p.at_micros).await
}
