//! Writing and withdrawing own list records on a replica.

use crate::transport::net::{NetError, NetResult, PeerId, Replica};

use super::record::{decode, encode, key_for, AclKind, AclValue, Via};
use super::record::{MAX_NOTE_CHARS, RECORD_TIME_END_MICROS};

fn check(r: &dyn Replica, v: &AclValue) -> NetResult<()> {
    if v.note.chars().count() > MAX_NOTE_CHARS {
        return Err(NetError::Config("list record note is too long".into()));
    }
    if v.kind == AclKind::Boot && v.subject != r.me() {
        return Err(NetError::Config(
            "boot marker subject must be the own node".into(),
        ));
    }
    if v.kind == AclKind::Close && v.subject != r.me() {
        return Err(NetError::Config(
            "close record subject must be the own node".into(),
        ));
    }
    Ok(())
}

/// Whether the own live record under `key` is a valid record of this kind and subject and is not
/// a witness that the new record would turn into a vote.
async fn has_live(r: &dyn Replica, key: &[u8], v: &AclValue) -> NetResult<bool> {
    let Some(e) = r.get(r.me(), key).await? else {
        return Ok(false);
    };
    let same = decode(&e.value)
        .is_ok_and(|old| old.kind == v.kind && old.subject == v.subject && !promotes(&old, v));
    Ok(!e.is_tombstone() && same)
}

/// A witness is overwritten by a record of another origin, never the other way round.
fn promotes(old: &AclValue, new: &AclValue) -> bool {
    old.via == Via::Witness && new.via != Via::Witness
}

/// Writes the record with a time that is not earlier than `not_before`. `Ok(false)` — nothing is written:
/// a record with such a time is not counted, and it would block its key.
async fn write(r: &dyn Replica, key: &[u8], v: &AclValue, not_before: u64) -> NetResult<bool> {
    if not_before >= RECORD_TIME_END_MICROS {
        return Ok(false);
    }
    r.set_own_after(key, encode(v).into(), not_before).await?;
    Ok(true)
}

/// Writes the own record with the time `ts_micros`, over whatever lies under its key.
pub(super) async fn rewrite_at(r: &dyn Replica, v: &AclValue, ts_micros: u64) -> NetResult<()> {
    check(r, v)?;
    let key = key_for(v.kind, &v.subject);
    r.set_own_at(&key, encode(v).into(), ts_micros).await
}

/// Writes the own record under the key of its kind. `Ok(true)` — written; `Ok(false)` — the own live
/// record of the same kind and subject exists, the first one wins and nothing is written; the exception
/// is an own witness, which a record of another origin replaces.
pub async fn ensure(r: &dyn Replica, v: &AclValue) -> NetResult<bool> {
    ensure_after(r, v, 0).await
}

/// `ensure` with a time that is not earlier than `not_before`.
pub async fn ensure_after(r: &dyn Replica, v: &AclValue, not_before: u64) -> NetResult<bool> {
    check(r, v)?;
    let key = key_for(v.kind, &v.subject);
    if has_live(r, &key, v).await? {
        return Ok(false);
    }
    write(r, &key, v, not_before).await
}

/// Writes the own record over whatever lies under its key, without comparing with the old one.
pub async fn rewrite(r: &dyn Replica, v: &AclValue) -> NetResult<()> {
    rewrite_after(r, v, 0).await.map(|_| ())
}

/// `rewrite` with a time that is not earlier than `not_before`; `Ok(false)` — nothing is written.
pub async fn rewrite_after(r: &dyn Replica, v: &AclValue, not_before: u64) -> NetResult<bool> {
    check(r, v)?;
    write(r, &key_for(v.kind, &v.subject), v, not_before).await
}

/// Puts a tombstone on the own record. `Ok(false)` — no record or already a tombstone, nothing written.
pub async fn withdraw(r: &dyn Replica, kind: AclKind, subject: PeerId) -> NetResult<bool> {
    let key = key_for(kind, &subject);
    let live = r
        .get(r.me(), &key)
        .await?
        .is_some_and(|e| !e.is_tombstone());
    if !live {
        return Ok(false);
    }
    r.del_own(&key).await?;
    Ok(true)
}
