//! Waking a waiting retry on a `hello` of an absent member (`Redial::heard`).
//!
//! What it does: makes the retry due at once, and keeps a growing gap between such wake-ups of one id, because a
//! `hello` repeats every 30 s. What it doesn't do: it changes neither the address nor the failure count, so a dial
//! that fails again goes on up the ladder. Links: `dial::PeerDialer::on_heard` calls it.

use std::time::Duration;

use crate::node::output::short_peer_id;
use crate::transport::net::PeerId;
use tokio::time::Instant;

use super::{DialState, Redial};

/// Gap after the first wake-up; it doubles with each next one.
const HEARD_GAP_FIRST: Duration = Duration::from_secs(60);
/// Largest gap between wake-ups.
const HEARD_GAP_CAP: Duration = Duration::from_secs(300);
/// Doublings after which the gap is at the cap; keeps the shift small.
const MAX_DOUBLINGS: u32 = 3;

/// The last wake-up by a `hello` of one id and the number of wake-ups since the last reset.
#[derive(Debug, Default)]
pub(super) struct HeardGap {
    last: Option<Instant>,
    wakes: u32,
    /// The next dial follows a wake-up; any outcome clears it.
    dialing: bool,
}

impl HeardGap {
    /// The gap starts again from the first step; the time of the last wake-up stays.
    pub(super) fn reset(&mut self) {
        self.wakes = 0;
        self.dialing = false;
    }

    /// The outcome of the dial is known.
    pub(super) fn end_dial(&mut self) {
        self.dialing = false;
    }

    fn gap(&self) -> Duration {
        let doublings = self.wakes.saturating_sub(1).min(MAX_DOUBLINGS);
        (HEARD_GAP_FIRST * (1 << doublings)).min(HEARD_GAP_CAP)
    }

    fn is_open(&self, now: Instant) -> bool {
        self.last.is_none_or(|last| now >= last + self.gap())
    }

    fn record(&mut self, now: Instant) {
        self.last = Some(now);
        self.wakes = self.wakes.saturating_add(1);
        self.dialing = true;
    }
}

impl Redial {
    /// The known ids that have the short id `short`.
    pub(in crate::node) fn with_short_id(&self, short: &str) -> Vec<PeerId> {
        let ids = self.peers.keys().copied();
        ids.filter(|id| short_peer_id(id) == short).collect()
    }

    /// Whether a `hello` started the current retry of the peer; no peer — `false`.
    pub(in crate::node) fn is_heard_dial(&self, id: PeerId) -> bool {
        self.peers.get(&id).is_some_and(|p| p.heard.dialing)
    }

    /// A `hello` of the member arrived: a retry that waits for a later time becomes due `now`. `false` (nothing
    /// changes) for any other state, an unknown id, or a wake-up that comes before the gap is over.
    pub(in crate::node) fn heard(&mut self, id: PeerId, now: Instant) -> bool {
        let Some(peer) = self.peers.get_mut(&id) else {
            return false;
        };
        let ahead = matches!(peer.state, DialState::Waiting(at) if at > now);
        if !ahead || !peer.heard.is_open(now) {
            return false;
        }
        peer.heard.record(now);
        peer.state = DialState::Waiting(now);
        true
    }
}

#[cfg(test)]
#[path = "redial_heard_tests.rs"]
mod tests;
