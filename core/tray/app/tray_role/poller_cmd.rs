//! A tray menu command in the poller: dispatched by phase; outside the phase it needs, the command is
//! silently dropped.

use tokio::sync::mpsc::UnboundedReceiver;

use crate::tray::NodeCmd;

use super::overview_poll::fetch_node_reply;
use super::poller::{Poller, QuitTriggers};
use super::poller_exit::ExitEdit;
use super::poller_phase::Phase;

/// Whether the command changes node settings — the menu view must converge to the fact without waiting for a tick.
pub(super) fn changes_node_state(cmd: &NodeCmd) -> bool {
    matches!(
        cmd,
        NodeCmd::ToggleExit { .. }
            | NodeCmd::ToggleCountry { .. }
            | NodeCmd::ClearExits(_)
            | NodeCmd::SetExitServer { .. }
            | NodeCmd::SetTunnel(_)
    )
}

/// Whether the command asks for a snapshot right away: node edits and an explicit refresh.
pub(super) fn wants_snapshot(cmd: &NodeCmd) -> bool {
    changes_node_state(cmd) || matches!(cmd, NodeCmd::Refresh)
}

/// A tray menu command: dispatched by phase.
pub(super) async fn on_cmd(
    poller: &mut Poller,
    phase: Phase,
    quit_triggers: &mut QuitTriggers,
    cmds: &mut UnboundedReceiver<NodeCmd>,
    cmd: NodeCmd,
) -> Result<Phase, i32> {
    let online = matches!(phase, Phase::OwnNode { .. } | Phase::ForeignNode { .. });
    match cmd {
        NodeCmd::Start if matches!(phase, Phase::Absent) => {
            let fetch = fetch_node_reply(poller.port, &poller.token_path);
            match quit_triggers.race_with_quit(fetch).await {
                Ok(reply) => Ok(poller.enter(reply, true, false)),
                Err(by) => Err(poller.quit_tray(by, phase).await),
            }
        }
        NodeCmd::Start => Ok(phase),
        // Commands that arrive during the procedure are dropped by `stop_button` — before the result view.
        NodeCmd::Stop if online => Ok(poller.stop_button(phase, cmds).await),
        NodeCmd::Stop => Ok(phase),
        NodeCmd::ToggleExit { slot, id } => {
            Ok(edit_exit(poller, phase, slot, ExitEdit::Toggle(id)).await)
        }
        NodeCmd::ToggleCountry { slot, code } => {
            Ok(edit_exit(poller, phase, slot, ExitEdit::ToggleCountry(code)).await)
        }
        NodeCmd::ClearExits(slot) => Ok(edit_exit(poller, phase, slot, ExitEdit::Clear).await),
        NodeCmd::CopyInvite(slot) if online => {
            poller.copy_invite(slot.as_deref()).await;
            Ok(phase)
        }
        NodeCmd::CopyInvite(_) => Ok(phase),
        NodeCmd::SetExitServer { slot, on } if online => {
            poller.send_exit_server(slot.as_deref(), on).await;
            Ok(phase)
        }
        NodeCmd::SetExitServer { .. } => Ok(phase),
        NodeCmd::SetTunnel(on) if online => {
            poller.send_tunnel(on).await;
            Ok(phase)
        }
        NodeCmd::SetTunnel(_) => Ok(phase),
        // Only the tick reset in `step` matters: nothing to send, the phase stays.
        NodeCmd::Refresh => Ok(phase),
    }
}

/// Sends an edit of the exit choice; without a running node the edit is dropped.
async fn edit_exit(
    poller: &mut Poller,
    phase: Phase,
    slot: Option<String>,
    edit: ExitEdit,
) -> Phase {
    if matches!(phase, Phase::OwnNode { .. } | Phase::ForeignNode { .. }) {
        poller.send_exit_edit(slot.as_deref(), edit).await;
    }
    phase
}

#[cfg(test)]
#[path = "poller_cmd_tests.rs"]
mod tests;
