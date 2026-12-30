//! The dial task: connects to a discovered member and runs the handshake as the initiator.
//!
//! What it does: `dial_peer` — one attempt from the connection to the handshake outcome.
//! What it doesn't do: no pauses and no decisions — see `dial` and `redial`.

use std::sync::Arc;
use std::time::Duration;

use tokio::sync::mpsc;
use tokio::time::timeout;

use crate::members::handshake;
use crate::members::membership::{self, MemberContext};
use crate::node::output::short_peer_id;
use crate::transport::net::{NetStack, PeerAddr, PeerConn, AUTH};

use super::dial_outcome::{report_failure, say_initiator_success, DialFailed, DialRefusal};

/// Limit of one connection attempt. It is longer than the `connect` limit of each transport, so the transport
/// ends a dial itself: its wait for a dial slot and its phases have their own limits.
pub(crate) const DIAL_LIMIT: Duration = Duration::from_secs(45);

/// Dials the discovered member and runs the handshake as the initiator. A failure goes
/// not as a log line but through the `failed` channel with the same text (`report_failure`) —
/// `PeerDialer::on_dial_failed` decides, loudly or quietly.
pub(super) async fn dial_peer(
    stack: NetStack,
    addr: PeerAddr,
    ctx: MemberContext,
    attempt: u32,
    failed: mpsc::UnboundedSender<DialFailed>,
) {
    let peer = addr.id;
    let conn = match connect(&stack, &addr).await {
        Ok(conn) => conn,
        Err((reason, answered)) => {
            let refusal = DialRefusal::NotRefused;
            report_failure(&ctx, &failed, peer, reason, refusal, answered);
            return;
        }
    };
    let result = handshake::initiate(&conn, &ctx).await;
    match result {
        Ok(()) => {
            ctx.members.end_dial(peer);
            say_initiator_success(&peer, attempt);
            membership::hold_conn_until_closed(conn, peer, ctx).await;
        }
        Err(e) => {
            let reason = format!("handshake with {}: refused — {e:#}", short_peer_id(&peer));
            let refusal = DialRefusal::of(&e);
            // The connection was open, so the member answered. A refusal does not count.
            let answered = refusal == DialRefusal::NotRefused;
            report_failure(&ctx, &failed, peer, reason, refusal, answered);
        }
    }
}

/// The connection to `addr` within `DIAL_LIMIT`. A failure gives its text and whether the member answered.
async fn connect(stack: &NetStack, addr: &PeerAddr) -> Result<Arc<dyn PeerConn>, (String, bool)> {
    let id = short_peer_id(&addr.id);
    match timeout(DIAL_LIMIT, stack.connect_addr(addr, AUTH)).await {
        Ok(Ok(conn)) => Ok(conn),
        Ok(Err(e)) => {
            let answered = e.member_answered();
            let e = e.into_anyhow();
            Err((format!("no connection to {id}: {e}"), answered))
        }
        Err(_) => {
            let secs = DIAL_LIMIT.as_secs();
            let reason = format!("no connection to {id}: didn't finish within {secs} s");
            Err((reason, false))
        }
    }
}

#[cfg(test)]
#[path = "dial_task_tests.rs"]
mod tests;
