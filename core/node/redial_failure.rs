//! Why a dial failed, as far as the pause before the next attempt cares.
//!
//! What it does: names the reason that `Redial::failed` takes. What it doesn't do: it computes no pause — see
//! `redial`. Links: `dial::PeerDialer` picks the reason of a failed dial.

/// The reason of a failed dial.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::node) enum Failure {
    /// The ladder up to the long pause.
    Ordinary,
    /// The other side refused us as not admitted yet: the pause never reaches `REDIAL_LONG`, since the admission
    /// record may arrive at any moment.
    Unlisted,
}
