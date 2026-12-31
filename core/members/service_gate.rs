//! The service gate of a member: the stack serves and dials only the nodes that the membership list lets in.
//!
//! What it does: builds the gate over the `AccessView` and closes the connections it refuses now, the broadcast
//! links `SYNC_GRACE` later.
//! What it does not do: it does not decide who is a member (`access`).

use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Duration;

use crate::members::access::view::{AccessView, ACCESS_CLOSE_CODE};
use crate::members::membership::Members;
use crate::node::output::{say, spawn};
use crate::transport::net::{
    CloseWith, NetStack, PeerId, ServiceGate, ServiceId, WeakStack, AUTH, INVITE, SYNC,
};

/// How long an open broadcast link of a denied node still sends. The record of an exclusion goes out on it:
/// an excluded node that does not get the record goes on handing out the network key by its invites.
const SYNC_GRACE: Duration = Duration::from_secs(1);

impl Members {
    /// Gates the services of `stack` by the membership list and remembers the stack for `cut_services`.
    pub fn guard_services(&self, stack: &NetStack) {
        let _ = self.stack.set(stack.downgrade());
        stack.set_service_gate(gate_of(self.access()));
    }

    /// Closes the service connections of the nodes denied now, their broadcast links after `SYNC_GRACE`.
    /// Nothing is accepted from such a link in the meantime: the topic asks the gate about each frame.
    pub(crate) fn cut_services(&self) {
        let Some(stack) = self.stack.get().and_then(WeakStack::upgrade) else {
            return;
        };
        say_closed(stack.close_refused(|_, svc| svc != SYNC));
        let waiting = stack.refused_on(SYNC);
        if !waiting.is_empty() {
            spawn(cut_later(stack.downgrade(), waiting));
        }
    }
}

/// Asks the gate again after the wait: a node taken back in the meantime keeps its link. Closes the links of
/// `waiting` only: a node denied later has its own full wait, which the task of its own call ends.
async fn cut_later(stack: WeakStack, waiting: BTreeSet<PeerId>) {
    tokio::time::sleep(SYNC_GRACE).await;
    let due = |peer, _| waiting.contains(&peer);
    say_closed(stack.upgrade().map_or(0, |s| s.close_refused(due)));
}

fn say_closed(closed: usize) {
    if closed == 0 {
        return;
    }
    say(
        "access",
        format!("acl: closed {closed} service connection(s) of denied nodes"),
    );
}

/// The gate holds the view only: with the stack inside, the stack would keep itself alive.
fn gate_of(view: AccessView) -> ServiceGate {
    Arc::new(move |peer, svc| verdict(&view, peer, svc))
}

/// AUTH and INVITE are open to everyone: they are how a node gets in. That this node has left refuses
/// nobody: it must still send the record about it.
fn verdict(view: &AccessView, peer: PeerId, svc: ServiceId) -> Result<(), CloseWith> {
    if svc == AUTH || svc == INVITE {
        return Ok(());
    }
    view.check_neighbour(peer).map_err(|deny| CloseWith {
        code: ACCESS_CLOSE_CODE,
        reason: deny.wire_reason(),
    })
}

#[cfg(test)]
#[path = "service_gate_tests.rs"]
mod tests;
