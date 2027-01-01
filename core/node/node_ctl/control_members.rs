//! Page actions on the membership list: the bodies of `NodeControl::members` and `member_action` for `NodeCtl`.
//! The request is parsed here, the decision is made by `access::actions::apply`.

use std::sync::Arc;

use crate::members::access::actions::{apply, ActionRefusal, MemberAction};
use crate::members::access::report::{members_reply, stamp_last_seen};
use crate::members::access::view::Verdicts;
use crate::node::RunningNode;
use crate::transport::net::PeerId;
use crate::transport::net_mainline::unix_now;
use crate::web_gui::{
    ActionError, MemberActionReq, MemberError, MemberFuture, MembersReply, NetRoles, OwnName,
};

use super::control_invites::refused;
use super::members_seen::seen_ages;
use super::state::NodeCtl;

impl NodeCtl {
    pub(super) fn members_impl(&self) -> MemberFuture {
        match self.running_node_for_read() {
            Ok(node) => Box::pin(async move { reply_of(&node, None).await }),
            Err(e) => failed(MemberError::Action(e)),
        }
    }

    /// The live name and the id of the running node.
    pub(super) fn own_name_impl(&self) -> Option<OwnName> {
        let node = self
            .ctl_shared
            .ctl_state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .node
            .clone()?;
        Some(OwnName {
            name: node.current_name(),
            id: node.id.to_string(),
        })
    }

    /// The roles from the published verdicts; read without waiting.
    pub(super) fn net_roles_impl(&self) -> Option<NetRoles> {
        let node = self
            .ctl_shared
            .ctl_state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .node
            .clone()?;
        let v = node.access.view.verdicts()?;
        Some(NetRoles::of(&node.net_root, &v, &node.members))
    }

    pub(super) fn member_action_impl(&self, req: MemberActionReq) -> MemberFuture {
        let node = match self.running_node_for_action() {
            Ok(node) => node,
            Err(e) => return failed(MemberError::Action(e)),
        };
        match parse_action(req) {
            Ok(act) => Box::pin(async move { run_action(&node, act).await }),
            Err(e) => failed(e),
        }
    }
}

fn failed(e: MemberError) -> MemberFuture {
    Box::pin(async move { Err(e) })
}

fn invalid(what: &str) -> MemberError {
    MemberError::Action(ActionError::Invalid(format!(
        "{what}: a full member id (64 hex digits) is needed"
    )))
}

pub(super) fn parse_id(id: &str) -> Result<PeerId, MemberError> {
    id.trim().parse().map_err(|_| invalid("id"))
}

/// The page request as a list action; a bad id is `Invalid`.
pub(super) fn parse_action(req: MemberActionReq) -> Result<MemberAction, MemberError> {
    match req {
        MemberActionReq::Exclude { id, reason } => {
            Ok(MemberAction::Exclude(parse_id(&id)?, reason))
        }
        MemberActionReq::Unexclude(id) => Ok(MemberAction::Unexclude(parse_id(&id)?)),
        MemberActionReq::Admit(id) => Ok(MemberAction::Admit(parse_id(&id)?)),
        MemberActionReq::Block(id) => Ok(MemberAction::Block(parse_id(&id)?)),
        MemberActionReq::Unblock(id) => Ok(MemberAction::Unblock(parse_id(&id)?)),
        MemberActionReq::Grant(id) => Ok(MemberAction::Grant(parse_id(&id)?)),
        MemberActionReq::Revoke(id) => Ok(MemberAction::Revoke(parse_id(&id)?)),
        MemberActionReq::Close => Ok(MemberAction::Close),
        MemberActionReq::Leave => Ok(MemberAction::Leave),
    }
}

/// A refusal of the action as the page error: a code with a message, or an internal failure.
pub(super) fn refusal_error(r: ActionRefusal) -> MemberError {
    match r {
        ActionRefusal::SelfTarget => refused("self_target", "this is your own computer"),
        ActionRefusal::NotMember => refused("not_member", "this member is not in the list"),
        ActionRefusal::Left => refused("left", "this member has left the town"),
        ActionRefusal::NotPending => refused("not_pending", "This member isn't waiting to join"),
        ActionRefusal::NotAdmin => refused("not_admin", "only admins can do this in this town"),
        ActionRefusal::Creator => {
            refused("creator", "the creator of this town always stays an admin")
        }
        ActionRefusal::LastAdmin => refused(
            "last_admin",
            "you are the only admin. Make another member an admin or delete the town.",
        ),
        ActionRefusal::Closed => refused("network_deleted", "an admin deleted this town"),
        ActionRefusal::NoEffect => {
            refused("no_effect", "The change did not take effect. Try again.")
        }
        ActionRefusal::Write(m) => MemberError::Action(ActionError::Internal(m)),
    }
}

async fn run_action(node: &RunningNode, act: MemberAction) -> Result<MembersReply, MemberError> {
    let changed = apply(&node.access, act).await.map_err(refusal_error)?;
    reply_of(node, Some(changed)).await
}

async fn reply_of(node: &RunningNode, changed: Option<bool>) -> Result<MembersReply, MemberError> {
    let v = verdicts_of(node).await?;
    let mut reply = members_reply(
        &v,
        &node.members,
        &node.current_name(),
        &node.access.view.refusals(),
        changed,
    );
    stamp_last_seen(&mut reply, &seen_ages(node, unix_now()).await);
    Ok(reply)
}

/// The published verdicts, or a fresh recompute when nothing is published yet.
async fn verdicts_of(node: &RunningNode) -> Result<Arc<Verdicts>, MemberError> {
    match node.access.view.verdicts() {
        Some(v) => Ok(v),
        None => node
            .access
            .refresh()
            .await
            .map_err(|e| MemberError::Action(ActionError::Internal(e.to_string()))),
    }
}

#[cfg(test)]
#[path = "control_members_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "control_members_gate_tests.rs"]
mod gate_tests;
