//! The body of `NodeControl::member_log` for `NodeCtl`: the log of another member.

use crate::member_log::dial::{read_member_log, LogDialError, REPLY_DEADLINE};
use crate::members::access::actions::ActionRefusal;
use crate::node::RunningNode;
use crate::web_gui::{MemberError, MemberLogFuture};

use super::control_invites::refused;
use super::control_members::{parse_id, refusal_error};
use super::state::NodeCtl;

impl NodeCtl {
    pub(super) fn member_log_impl(&self, id: String) -> MemberLogFuture {
        let node = self.running_node_for_read().map_err(MemberError::Action);
        Box::pin(async move { read(&*node?, &id).await })
    }
}

async fn read(
    node: &RunningNode,
    id: &str,
) -> Result<tokio::sync::mpsc::Receiver<bytes::Bytes>, MemberError> {
    let peer = parse_id(id)?;
    if peer == node.id {
        return Err(refusal_error(ActionRefusal::SelfTarget));
    }
    read_member_log(&node.stack, &node.members, peer, REPLY_DEADLINE)
        .await
        .map_err(refusal)
}

/// The dial failure as the refusal of the page.
fn refusal(e: LogDialError) -> MemberError {
    match e {
        LogDialError::Offline => refused("member_offline", "This member is not online"),
        LogDialError::DeniedByMe => {
            refused("denied_by_me", "This computer does not accept this member")
        }
        LogDialError::DeniedByMember => refused(
            "denied_by_member",
            "This member does not accept this computer",
        ),
        LogDialError::Closed => refused("log_closed", "This member does not let you read the log"),
        LogDialError::Busy => refused("log_busy", "That device already sends its log to a member"),
        LogDialError::Empty => refused("log_empty", "That device has no log to send"),
        LogDialError::Unsupported => refused("log_unsupported", "That device cannot send its log"),
        LogDialError::Failed(why) => {
            refused("log_failed", &format!("The log did not arrive: {why}"))
        }
    }
}

#[cfg(test)]
#[path = "control_member_log_tests.rs"]
mod tests;
