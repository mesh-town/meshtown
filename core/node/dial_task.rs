//! The dial task: connects to a discovered member and runs the handshake as the initiator.
//!
//! What it does: `dial_peer` — one attempt from the connection to the handshake outcome.
//! What it doesn't do: no pauses and no decisions — see `dial` and `redial`.

use std::time::Duration;

use tokio::sync::mpsc;
use tokio::time::timeout;

use crate::members::handshake;
use crate::members::membership::{self, MemberContext};
use crate::node::output::short_peer_id;
use crate::transport::net::{NetStack, PeerAddr, AUTH};

use super::dial_outcome::{report_failure, say_initiator_success, DialFailed, DialRefusal};

/// Limit of one connection attempt. It is longer than the `connect` limit of each transport.
pub(crate) const DIAL_LIMIT: Duration = Duration::from_secs(28);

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
    let connecting = stack.connect_addr(&addr, AUTH);
    let conn = match timeout(DIAL_LIMIT, connecting).await {
        Ok(Ok(conn)) => conn,
        Ok(Err(e)) => {
            let e = e.into_anyhow();
            report_failure(
                &ctx,
                &failed,
                peer,
                format!("no connection to {}: {e}", short_peer_id(&peer)),
                DialRefusal::NotRefused,
            );
            return;
        }
        Err(_) => {
            report_failure(
                &ctx,
                &failed,
                peer,
                format!(
                    "no connection to {}: didn't finish within {} s",
                    short_peer_id(&peer),
                    DIAL_LIMIT.as_secs()
                ),
                DialRefusal::NotRefused,
            );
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
            report_failure(
                &ctx,
                &failed,
                peer,
                format!("handshake with {}: refused — {e:#}", short_peer_id(&peer)),
                DialRefusal::of(&e),
            );
        }
    }
}

#[cfg(test)]
#[path = "dial_task_tests.rs"]
mod tests;
