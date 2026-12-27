//! Why a dial failed, as far as the pause before the next attempt cares.
//!
//! What it does: names the reason that `Redial::failed` takes, and shortens the waits after an answer once no
//! member is linked (`Redial::shorten_answered`). What it doesn't do: the pause itself is computed in `redial`.
//! Links: `dial::PeerDialer` picks the reason of a failed dial and calls the shortening.

use tokio::time::Instant;

#[cfg(test)]
use crate::transport::net::PeerId;

use super::{DialState, Redial, REDIAL_CAP};

/// The reason of a failed dial.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::node) enum Failure {
    /// The ladder up to the long pause.
    Ordinary,
    /// The other side refused us as not admitted yet: the pause never reaches `REDIAL_LONG`, since the admission
    /// record may arrive at any moment.
    Unlisted,
    /// The member answered, but no path was found. Other members are linked: the ladder is the ordinary one.
    Answered,
    /// The member answered, and no member at all is linked: nobody can wake the retry, so the pause stays on the
    /// ladder up to `REDIAL_CAP`.
    AnsweredAlone,
}

impl Failure {
    /// The reason of a dial that found no path. `answered` — the member answered; `alone` — no member is linked.
    pub(in crate::node) fn of_path(answered: bool, alone: bool) -> Self {
        match (answered, alone) {
            (false, _) => Failure::Ordinary,
            (true, false) => Failure::Answered,
            (true, true) => Failure::AnsweredAlone,
        }
    }

    pub(super) fn is_answered(self) -> bool {
        matches!(self, Failure::Answered | Failure::AnsweredAlone)
    }
}

impl Redial {
    /// No member is linked any more: a retry that waits after an answer of the member becomes due no later than
    /// `REDIAL_CAP` from `now`. Other ids stay as they are.
    pub(in crate::node) fn shorten_answered(&mut self, now: Instant) {
        let limit = now + REDIAL_CAP;
        for peer in self.peers.values_mut().filter(|p| p.answered) {
            if matches!(peer.state, DialState::Waiting(at) if at > limit) {
                peer.state = DialState::Waiting(limit);
            }
        }
    }

    /// The ids with their deadlines, for tests.
    #[cfg(test)]
    pub(in crate::node) fn due_of(&self, id: PeerId) -> Option<Instant> {
        self.peers.get(&id).and_then(|p| p.state.due())
    }
}
