//! Why a dial failed, as far as the pause before the next attempt cares.
//!
//! What it does: names the reason that `Redial::failed` takes, keeps what the failures of one series showed about
//! the answers of a member (`Series`), and shortens the waits of answering members once no member is linked
//! (`Redial::shorten_answered`). What it doesn't do: the pause itself is computed in `redial`.
//! Links: `dial::PeerDialer` picks the reason of a failed dial and calls the shortening.

use tokio::time::Instant;

#[cfg(test)]
use crate::transport::net::PeerId;

use super::{DialState, Redial, REDIAL_CAP};

/// Silent failures in a row after which a member no longer counts as answering.
const SILENT_IN_A_ROW: u32 = 3;

/// The reason of a failed dial. `Alone` — no member at all is linked, so nobody can wake the retry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::node) enum Failure {
    /// The other side refused us as not admitted yet: the pause never reaches `REDIAL_LONG`, since the admission
    /// record may arrive at any moment.
    Unlisted,
    /// The member answered, but the dial failed. Other members are linked.
    Answered,
    AnsweredAlone,
    /// The member did not answer, or it refused us. Other members are linked.
    Silent,
    SilentAlone,
}

impl Failure {
    /// The reason of a dial that was not refused as unlisted. `answered` — the member answered; `alone` — no
    /// member is linked.
    pub(in crate::node) fn of_path(answered: bool, alone: bool) -> Self {
        match (answered, alone) {
            (true, false) => Failure::Answered,
            (true, true) => Failure::AnsweredAlone,
            (false, false) => Failure::Silent,
            (false, true) => Failure::SilentAlone,
        }
    }

    pub(super) fn is_alone(self) -> bool {
        matches!(self, Failure::AnsweredAlone | Failure::SilentAlone)
    }
}

/// What one series of failures showed: `None` — the member never answered; `Some(n)` — it answered, and the `n`
/// failures in a row since then were silent.
#[derive(Debug, Default, Clone, Copy)]
pub(super) struct Series(Option<u32>);

impl Series {
    pub(super) fn note(&mut self, why: Failure) {
        match why {
            Failure::Answered | Failure::AnsweredAlone => self.0 = Some(0),
            Failure::Silent | Failure::SilentAlone => self.0 = self.0.map(|n| n.saturating_add(1)),
            Failure::Unlisted => {}
        }
    }

    /// The member answered in this series and has been silent fewer than `SILENT_IN_A_ROW` times since.
    pub(super) fn is_answering(self) -> bool {
        self.0.is_some_and(|silent| silent < SILENT_IN_A_ROW)
    }
}

impl Redial {
    /// No member is linked any more: the waiting retry of an answering member becomes due no later than
    /// `REDIAL_CAP` from `now`. Other ids stay as they are.
    pub(in crate::node) fn shorten_answered(&mut self, now: Instant) {
        let limit = now + REDIAL_CAP;
        for peer in self.peers.values_mut().filter(|p| p.series.is_answering()) {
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
