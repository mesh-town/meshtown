//! Member actions of a managed network: who may do what, and the records of the role actions.
//!
//! What it does: `gate` answers the refusals that depend on the state of the network and the role of this
//! node; `grant`, `revoke` and `close` write the records of power.
//! What it doesn't do: the checks shared by all actions live in `actions`.

use crate::transport::net::{NetResult, PeerId};
use crate::transport::net_mainline::unix_now;

use super::actions::{ActionRefusal, MemberAction};
use super::floor::{Floor, Standing};
use super::freeze_write::freeze_first;
use super::keep_removals::rewrite_keeping;
use super::record::{self, AclKind, AclValue, Via};
use super::runtime::Access;
use super::view::Verdicts;

type Refusal = Result<(), ActionRefusal>;

/// The refusals of the network state and of the role, before the checks shared by all actions.
pub(super) fn gate(me: PeerId, root: PeerId, v: &Verdicts, act: &MemberAction) -> Refusal {
    if v.ledger.closed.is_some() {
        return Err(ActionRefusal::Closed);
    }
    if v.ledger.excluded.contains_key(&me) {
        return Ok(());
    }
    match act {
        MemberAction::Leave if is_last_admin(me, v) => Err(ActionRefusal::LastAdmin),
        MemberAction::Leave | MemberAction::Block(_) | MemberAction::Unblock(_) => Ok(()),
        other => power_gate(me, root, v, other),
    }
}

/// Whether the admission is the return of an excluded node: an admin needs no request for it.
pub(super) fn returns(v: &Verdicts, p: &PeerId) -> bool {
    v.ledger.excluded.contains_key(p)
}

fn is_last_admin(me: PeerId, v: &Verdicts) -> bool {
    v.ledger.is_admin(&me) && v.ledger.admins.len() == 1
}

/// An action of power: only an admin, and never against the creator.
fn power_gate(me: PeerId, root: PeerId, v: &Verdicts, act: &MemberAction) -> Refusal {
    if !v.ledger.is_admin(&me) {
        return Err(ActionRefusal::NotAdmin);
    }
    match act {
        MemberAction::Exclude(p, _) if *p == root => Err(ActionRefusal::Creator),
        MemberAction::Grant(p) if !v.ledger.is_member(p) => Err(ActionRefusal::NotMember),
        MemberAction::Revoke(p) if *p == root => Err(ActionRefusal::Creator),
        MemberAction::Revoke(p) if !v.ledger.is_member(p) => Err(ActionRefusal::NotMember),
        MemberAction::Revoke(p) if *p == me && is_last_admin(me, v) => {
            Err(ActionRefusal::LastAdmin)
        }
        _ => Ok(()),
    }
}

pub(super) fn record_of(kind: AclKind, subject: PeerId) -> AclValue {
    AclValue {
        kind,
        subject,
        via: Via::None,
        made_unix: unix_now(),
        note: String::new(),
    }
}

/// Gives the role. The own takeback is withdrawn first; when the role does not come back with that,
/// a new grant is written.
pub(super) async fn grant(a: &Access, v: &Verdicts, p: PeerId) -> NetResult<bool> {
    if v.ledger.is_admin(&p) {
        return Ok(false);
    }
    if record::withdraw(&*a.shared, AclKind::Revoke, p).await? {
        return grant_after_takeback(a, p).await;
    }
    write_power(a, v, AclKind::Grant, p, Standing::floor).await
}

/// The lists changed already; the new grant is written over the list as it is now.
async fn grant_after_takeback(a: &Access, p: PeerId) -> NetResult<bool> {
    let now = a.refresh().await?;
    if !now.ledger.is_admin(&p) {
        write_power(a, &now, AclKind::Grant, p, Standing::floor).await?;
    }
    Ok(true)
}

/// Writes a record of power that is not earlier than the records it replaces.
async fn write_power(
    a: &Access,
    v: &Verdicts,
    kind: AclKind,
    p: PeerId,
    floor: Floor,
) -> NetResult<bool> {
    let not_before = floor(&v.ledger.standing, a.me, kind, p);
    rewrite_keeping(a, &record_of(kind, p), not_before).await
}

/// Takes the role away.
pub(super) async fn revoke(a: &Access, v: &Verdicts, p: PeerId, floor: Floor) -> NetResult<bool> {
    if !v.ledger.is_admin(&p) {
        return Ok(false);
    }
    let not_before = floor(&v.ledger.standing, a.me, AclKind::Revoke, p);
    let not_before = freeze_first(a, v, p, not_before).await?;
    record::rewrite_after(&*a.shared, &record_of(AclKind::Revoke, p), not_before).await
}

/// Deletes the network: the record names its author as the subject. It is written again over an earlier
/// own record, because the network is still open here.
pub(super) async fn close(a: &Access, v: &Verdicts) -> NetResult<bool> {
    write_power(a, v, AclKind::Close, a.me, Standing::first_floor).await
}

#[cfg(test)]
#[path = "actions_managed_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "actions_managed_grant_tests.rs"]
mod grant_tests;

#[cfg(test)]
#[path = "actions_managed_return_tests.rs"]
mod return_tests;

#[cfg(test)]
#[path = "actions_effect_tests.rs"]
mod effect_tests;

#[cfg(test)]
#[path = "actions_removal_tests.rs"]
mod removal_tests;

#[cfg(test)]
#[path = "actions_managed_support.rs"]
mod support;

#[cfg(test)]
#[path = "actions_turn_tests.rs"]
mod turn_tests;

#[cfg(test)]
#[path = "freeze_confirm_tests.rs"]
mod confirm_tests;

#[cfg(test)]
#[path = "freeze_confirm_cause_tests.rs"]
mod cause_tests;
#[cfg(test)]
#[path = "freeze_draft_step_tests.rs"]
mod draft_step_tests;
#[cfg(test)]
#[path = "freeze_draft_tests.rs"]
mod draft_tests;

#[cfg(test)]
#[path = "freeze_confirm_scene_tests.rs"]
mod confirm_scene_tests;
#[cfg(test)]
#[path = "freeze_confirm_forgery_tests.rs"]
mod forgery_tests;
#[cfg(test)]
#[path = "freeze_confirm_gap_tests.rs"]
mod gap_tests;

#[cfg(test)]
#[path = "freeze_write_tests.rs"]
mod freeze_tests;

#[cfg(test)]
#[path = "freeze_write_scene_tests.rs"]
mod freeze_scene_tests;

#[cfg(test)]
#[path = "freeze_write_model_tests.rs"]
mod freeze_model_tests;

#[cfg(test)]
#[path = "freeze_write_return_tests.rs"]
mod freeze_return_tests;

#[cfg(test)]
#[path = "keep_removals_branch_tests.rs"]
mod keep_removals_branch_tests;
#[cfg(test)]
#[path = "keep_removals_round_tests.rs"]
mod keep_removals_round_tests;
#[cfg(test)]
#[path = "keep_removals_scene_tests.rs"]
mod keep_removals_scene_tests;
#[cfg(test)]
#[path = "keep_removals_tests.rs"]
mod keep_removals_tests;
