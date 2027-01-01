//! The places of the incoming connections to shared ports and sites: TCP streams and UDP sessions.
//!
//! What it does: a limit for each of the two kinds, shared between members by the rules of `exit::limits`
//! (one member cannot take every place); the refusal when no place is free.
//! What it does not do: it does not watch the memory of the process.

use std::sync::OnceLock;
use std::time::Instant;

use anyhow::Result;

use super::frame::PORT_CODE_BUSY;
use super::server::send_reply_code;
use super::udp::MAX_UDP_SESSIONS_SERVED;
use crate::exit::{ExitLimits, StreamSlot};
use crate::members::membership::Members;
use crate::node::output::say;
use crate::transport::net::{BoxSend, PeerId};

/// Simultaneous TCP streams to shared ports and sites that the node serves.
pub(crate) const MAX_TCP_STREAMS_SERVED: u64 = 512;

/// The two sets of places. A clone shares the same places.
#[derive(Clone)]
pub(crate) struct Places {
    pub(crate) tcp: ExitLimits,
    pub(crate) udp: ExitLimits,
}

impl Places {
    /// Places of its own: `tcp` streams and `udp` sessions.
    pub(crate) fn new(tcp: u64, udp: u64) -> Places {
        Places {
            tcp: ExitLimits::fixed(tcp),
            udp: ExitLimits::fixed(udp),
        }
    }

    /// The places of the process: all networks of the node share them.
    pub(crate) fn process() -> Places {
        static PLACES: OnceLock<Places> = OnceLock::new();
        PLACES
            .get_or_init(|| Places::new(MAX_TCP_STREAMS_SERVED, MAX_UDP_SESSIONS_SERVED as u64))
            .clone()
    }
}

/// The log line of a refusal; the tail counts the refusals held back since the last line.
fn busy_text(label: &str, what: &str, reason: &str, held: u64) -> String {
    let tail = match held {
        0 => String::new(),
        n => format!(" (+{n} more, not logged)"),
    };
    format!("{label}: {what}: {reason}{tail}")
}

/// A place of `limits` for `peer`, or `None` after the busy reply. The log line is thinned, the reply is not.
/// `what` names the asked target in the line.
pub(super) async fn take_or_refuse(
    limits: &ExitLimits,
    send: &mut BoxSend,
    peer: PeerId,
    members: &Members,
    what: &str,
) -> Result<Option<StreamSlot>> {
    let now = Instant::now();
    let busy = match limits.try_admit(peer, now) {
        Ok(place) => return Ok(Some(place)),
        Err(busy) => busy,
    };
    if let Some(held) = limits.busy_line_due(peer, now) {
        let label = members.peer_label(peer);
        say("port", busy_text(&label, what, &busy.line(), held));
    }
    send_reply_code(send, PORT_CODE_BUSY).await?;
    Ok(None)
}

#[cfg(test)]
#[path = "places_tests.rs"]
mod tests;
