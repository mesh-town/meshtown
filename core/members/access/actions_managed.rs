//! Member actions of a managed network: who may do what, and the records of the role actions.
//!
//! What it does: `gate` answers the refusals that depend on the state of the network and the role of this
//! node; `grant`, `revoke` and `close` write the records of power.
//! What it doesn't do: the checks shared by all actions live in `actions`.

use crate::transport::net::{NetResult, PeerId};
use crate::transport::net_mainline::unix_now;

use super::actions::{ActionRefusal, MemberAction};
use super::authority::{Power, PowerIn};
use super::floor::{Floor, Standing};
use super::freeze_write::freeze_first;
use super::keep_list::rewrite_keeping;
use super::record::{self, tally_input, AclKind, AclValue, Via, ACL_PREFIX};
use super::runtime::Access;
use super::tally::{tally, Ledger};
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

/// Gives the role. The own revocation is withdrawn only when that alone gives the role back. Else it
/// stays, and a new grant is written after it: a freeze that names it keeps its cause until then.
pub(super) async fn grant(a: &Access, v: &Verdicts, p: PeerId) -> NetResult<bool> {
    if v.ledger.is_admin(&p) {
        return Ok(false);
    }
    let without = without_own_revocation(a, p).await?;
    if without.as_ref().is_some_and(|l| l.is_admin(&p)) {
        return record::withdraw(&*a.shared, AclKind::Revoke, p).await;
    }
    let floor = |l: &Ledger| l.standing.floor(a.me, AclKind::Grant, p);
    // A record that counts only without my revocation must not be later than the grant.
    let not_before = floor(&v.ledger).max(without.as_ref().map_or(0, floor));
    rewrite_keeping(a, &record_of(AclKind::Grant, p), not_before).await
}

/// The list without my revocation of `p`; `None` — there is no such record. No write.
async fn without_own_revocation(a: &Access, p: PeerId) -> NetResult<Option<Ledger>> {
    let entries = a.shared.scan(ACL_PREFIX).await?;
    let (mut input, _) = tally_input(a.root, a.me, &entries);
    let all = input.powers.len();
    let mine = |w: &PowerIn| w.author == a.me && w.subject == p && w.power == Power::Revoke;
    input.powers.retain(|w| !mine(w));
    Ok((input.powers.len() < all).then(|| tally(&input)))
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
#[path = "keep_list_additions_tests.rs"]
mod keep_list_additions_tests;
#[cfg(test)]
#[path = "keep_list_branch_tests.rs"]
mod keep_list_branch_tests;
#[cfg(test)]
#[path = "keep_list_model_tests.rs"]
mod keep_list_model_tests;
#[cfg(test)]
#[path = "keep_list_round_tests.rs"]
mod keep_list_round_tests;
#[cfg(test)]
#[path = "keep_list_scene_tests.rs"]
mod keep_list_scene_tests;
#[cfg(test)]
#[path = "keep_list_tests.rs"]
mod keep_list_tests;
