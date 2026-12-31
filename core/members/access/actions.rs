//! Member actions: exclude, unexclude, admit, block, unblock, grant, revoke, close, leave.
//!
//! What it does: checks the action against the current verdicts, writes the own record (exclusion,
//! admission or leave in the shared replica, block in the own one), recomputes and checks the effect.
//! What it doesn't do: no parsing of ids or HTTP (the node control layer does).

use std::sync::Arc;

use crate::node::output::say;
use crate::transport::net::{NetResult, PeerId};
use crate::transport::net_mainline::unix_now;

use super::actions_managed::{self, gate, returns};
use super::floor::{Floor, Standing};
use super::freeze_confirm::after_action;
use super::freeze_write::freeze_first;
use super::keep_removals::rewrite_keeping;
use super::record::{self, AclKind, AclValue, Via};
use super::runtime::Access;
use super::tally::How;
use super::view::Verdicts;

/// What the user asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MemberAction {
    /// The node and an optional note with the reason (stored in the exclusion record).
    Exclude(PeerId, Option<String>),
    Unexclude(PeerId),
    /// Let in a node that waits to join.
    Admit(PeerId),
    Block(PeerId),
    Unblock(PeerId),
    /// Make a member an admin.
    Grant(PeerId),
    /// Take the admin role away.
    Revoke(PeerId),
    /// Delete the network.
    Close,
    Leave,
}

/// Why an action is not done.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ActionRefusal {
    SelfTarget,
    NotMember,
    Left,
    NotPending,
    /// The action needs an admin and this node is not one.
    NotAdmin,
    /// The creator of the network stays an admin for good: neither excluded nor demoted.
    Creator,
    /// The only admin may neither leave nor give the role up.
    LastAdmin,
    /// The network has been deleted.
    Closed,
    /// The records are written or cannot be written, and the list does not show the change.
    NoEffect,
    Write(String),
}

fn value(kind: AclKind, subject: PeerId) -> AclValue {
    noted(kind, subject, String::new())
}

fn noted(kind: AclKind, subject: PeerId, note: String) -> AclValue {
    stamped(kind, subject, note, unix_now())
}

fn stamped(kind: AclKind, subject: PeerId, note: String, made_unix: u64) -> AclValue {
    AclValue {
        kind,
        subject,
        via: Via::None,
        made_unix,
        note,
    }
}

/// The checks in contract order: the rules of the network, left, self target, then the state of the subject.
fn check(a: &Access, v: &Verdicts, act: &MemberAction) -> Result<(), ActionRefusal> {
    gate(a.me, a.root, v, act)?;
    if matches!(act, MemberAction::Leave) {
        return Ok(());
    }
    refuse_if(has_left(a.me, v), ActionRefusal::Left)?;
    check_subject(a, v, act)
}

fn refuse_if(cond: bool, refusal: ActionRefusal) -> Result<(), ActionRefusal> {
    if cond {
        return Err(refusal);
    }
    Ok(())
}

/// The node is out of the list.
fn has_left(me: PeerId, v: &Verdicts) -> bool {
    v.ledger.excluded.contains_key(&me)
}

fn other_than(me: PeerId, p: &PeerId) -> Result<(), ActionRefusal> {
    refuse_if(*p == me, ActionRefusal::SelfTarget)
}

/// The self-target check and the state of the subject, by the kind of the action.
fn check_subject(a: &Access, v: &Verdicts, act: &MemberAction) -> Result<(), ActionRefusal> {
    use MemberAction::*;
    let me = a.me;
    match act {
        Exclude(p, _) => other_than(me, p).and_then(|_| exclude_known(v, p)),
        Admit(p) => other_than(me, p).and_then(|_| admit_pending(v, p)),
        Unexclude(p) | Block(p) | Unblock(p) => other_than(me, p),
        Grant(_) | Revoke(_) | Close | Leave => Ok(()),
    }
}

fn exclude_known(v: &Verdicts, p: &PeerId) -> Result<(), ActionRefusal> {
    let known = v.ledger.admitted.contains(p) || v.ledger.excluded.contains_key(p);
    refuse_if(!known, ActionRefusal::NotMember)
}

fn admit_pending(v: &Verdicts, p: &PeerId) -> Result<(), ActionRefusal> {
    let gone = v.ledger.how_excluded(p) == Some(How::Left);
    refuse_if(gone, ActionRefusal::Left)?;
    let known = v.ledger.admissions.contains_key(p) || returns(v, p) || v.ledger.is_member(p);
    refuse_if(!known, ActionRefusal::NotPending)
}

/// Writes the record of the action; `true` — something changed.
async fn write(a: &Access, v: &Verdicts, act: &MemberAction) -> NetResult<bool> {
    match act {
        MemberAction::Grant(p) => actions_managed::grant(a, v, *p).await,
        MemberAction::Revoke(p) => actions_managed::revoke(a, v, *p, Standing::first_floor).await,
        MemberAction::Close => actions_managed::close(a, v).await,
        _ => write_record(a, v, act).await,
    }
}

/// The second write of an action that the list does not show. An early time is enough in most cases;
/// the later one is used only when the list does not show the change.
async fn write_later(a: &Access, v: &Verdicts, act: &MemberAction) -> NetResult<bool> {
    match act {
        MemberAction::Exclude(p, note) => exclude(a, v, p, note.as_deref(), Standing::floor).await,
        MemberAction::Revoke(p) => actions_managed::revoke(a, v, *p, Standing::floor).await,
        _ => Ok(false),
    }
}

/// The exclusions, admissions, takebacks, blocks and leaving; the role actions are written by `write`.
async fn write_record(a: &Access, v: &Verdicts, act: &MemberAction) -> NetResult<bool> {
    use MemberAction::*;
    match act {
        Exclude(p, note) => exclude(a, v, p, note.as_deref(), Standing::first_floor).await,
        Unexclude(p) => record::withdraw(&*a.shared, AclKind::Exclude, *p).await,
        Admit(p) => admit(a, v, p).await,
        Block(p) => record::ensure(&*a.own, &value(AclKind::Block, *p)).await,
        Unblock(p) => record::withdraw(&*a.own, AclKind::Block, *p).await,
        Leave => exclude(a, v, &a.me, None, Standing::floor).await,
        Grant(_) | Revoke(_) | Close => Ok(false),
    }
}

/// An exclusion (the own leave is the exclusion of the own id); nothing to do when it stands.
async fn exclude(
    a: &Access,
    v: &Verdicts,
    p: &PeerId,
    note: Option<&str>,
    floor: Floor,
) -> NetResult<bool> {
    if v.ledger.excluded.contains_key(p) {
        return Ok(false);
    }
    let record = noted(AclKind::Exclude, *p, note.unwrap_or_default().to_owned());
    let not_before = floor(&v.ledger.standing, a.me, AclKind::Exclude, *p);
    if *p != a.me {
        let not_before = freeze_first(a, v, *p, not_before).await?;
        return record::rewrite_after(&*a.shared, &record, not_before).await;
    }
    record::ensure_after(&*a.shared, &record, not_before).await
}

/// Lets in a waiting or excluded node; nothing to do for one that is already a member.
async fn admit(a: &Access, v: &Verdicts, p: &PeerId) -> NetResult<bool> {
    if v.ledger.is_member(p) {
        return Ok(false);
    }
    let record = value(AclKind::Admit, *p);
    let not_before = v.ledger.standing.floor(a.me, AclKind::Admit, *p);
    rewrite_keeping(a, &record, not_before).await
}

/// Applies the action, one at a time, and recomputes the verdicts. `Ok(true)` — the lists changed. An action that the
/// new list does not show is refused.
pub async fn apply(a: &Access, act: MemberAction) -> Result<bool, ActionRefusal> {
    let _turn = a.acting().await;
    let verdicts = a.refresh().await.map_err(write_refusal)?;
    check(a, &verdicts, &act)?;
    let before = verdicts.clone();
    let changed = write(a, &verdicts, &act).await.map_err(write_refusal)?;
    let after = verdicts_after(a, verdicts, changed).await;
    let after = repeat_if_lost(a, after, &act, changed).await?;
    if let Some(now) = after.as_deref().filter(|_| changed) {
        after_action(a, &before, now).await;
    }
    let lost = after.is_some_and(|v| !took_effect(&v, a.me, &act));
    refuse_if(lost, ActionRefusal::NoEffect)?;
    Ok(changed)
}

/// Writes once more when the record was written and the new list does not show the change.
async fn repeat_if_lost(
    a: &Access,
    after: Option<Arc<Verdicts>>,
    act: &MemberAction,
    changed: bool,
) -> Result<Option<Arc<Verdicts>>, ActionRefusal> {
    let Some(v) = after else {
        return Ok(None);
    };
    if !changed || took_effect(&v, a.me, act) {
        return Ok(Some(v));
    }
    let again = write_later(a, &v, act).await.map_err(write_refusal)?;
    Ok(verdicts_after(a, v, again).await)
}

fn write_refusal(e: impl std::fmt::Display) -> ActionRefusal {
    ActionRefusal::Write(e.to_string())
}

/// The verdicts after the write; without a change the earlier ones still hold. `None` — the recompute
/// failed, so nothing can be said about the effect.
async fn verdicts_after(a: &Access, before: Arc<Verdicts>, changed: bool) -> Option<Arc<Verdicts>> {
    if !changed {
        return Some(before);
    }
    a.refresh()
        .await
        .map_err(|e| {
            say(
                "access",
                format!("acl recompute after an action failed: {e}"),
            )
        })
        .ok()
}

/// Whether the list shows what the action asked for. Takebacks and blocks are not checked:
/// a record of another member may keep the state.
fn took_effect(v: &Verdicts, me: PeerId, act: &MemberAction) -> bool {
    use MemberAction::*;
    match act {
        Exclude(p, _) => !v.ledger.is_member(p),
        Admit(p) => v.ledger.is_member(p),
        Grant(p) => v.ledger.is_admin(p),
        Revoke(p) => !v.ledger.is_admin(p),
        Close => v.ledger.closed.is_some(),
        Leave => !v.ledger.is_member(&me),
        Unexclude(_) | Block(_) | Unblock(_) => true,
    }
}

#[cfg(test)]
#[path = "actions_tests.rs"]
mod tests;
