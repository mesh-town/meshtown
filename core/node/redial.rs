//! State of redialing a not-yet-connected member: the last known address, the number
//! of consecutive failures and the time of the next attempt — separately for each id.
//!
//! What it does: for each discovered address decides whether to dial now; on a failure and on
//! a disconnect computes the pause before the next attempt (doubles up to a cap, then a long pause, with a
//! random addition). An answering member (`redial_failure`) gets no long pause while no member is linked.
//! What it doesn't do: doesn't dial a connection and knows nothing about the transport/`Members` — that is `dial.rs`;
//! takes time as an argument, doesn't read the clock itself. The wake-up by a `hello` of an absent member is in
//! `redial_heard`.
//! Links: `dial::PeerDialer` holds one `Redial` for all known ids that aren't connected yet.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use crate::transport::net::{PeerAddr, PeerId};
use tokio::time::Instant;

/// Pause before the first retry attempt.
pub(super) const REDIAL_FIRST: Duration = Duration::from_secs(5);
/// Cap on the pause between attempts.
pub(super) const REDIAL_CAP: Duration = Duration::from_secs(60);
/// Pause after a series of failures (from attempt `REDIAL_LONG_AFTER + 1`): the node rarely dials a peer that stays offline.
pub(super) const REDIAL_LONG: Duration = Duration::from_secs(600);
/// How many consecutive failures get the ordinary pause; after that — `REDIAL_LONG`.
pub(super) const REDIAL_LONG_AFTER: u32 = 4;
/// How many counter-dials in a row without a success are allowed.
pub(super) const COUNTER_BURST: u32 = 3;
/// Longest pause after a failed counter-dial. An incoming failure arrives once and a counter-dial series is usually
/// a single try, so a failed one must not move the peer to the long pause `REDIAL_LONG`.
pub(super) const COUNTER_RETRY: Duration = Duration::from_secs(40);

/// How many doubling steps still need counting: after that the pause hits `REDIAL_CAP` anyway,
/// and `1u64 << MAX_SHIFT` doesn't overflow for any `attempt`.
const MAX_SHIFT: u32 = 6;

/// Pause before attempt number `attempt` (1 is the first): `REDIAL_FIRST · 2^(attempt-1)` up to
/// `REDIAL_CAP` (from attempt `REDIAL_LONG_AFTER + 1` — `REDIAL_LONG`), plus a random addition of no
/// more than a quarter of the pause (`rnd` is a fraction of `u32::MAX`).
pub(super) fn redial_pause(attempt: u32, rnd: u32) -> Duration {
    if attempt > REDIAL_LONG_AFTER {
        return with_extra(REDIAL_LONG.as_millis() as u64, rnd);
    }
    ladder_pause(attempt, rnd)
}

/// The doubling pause of attempt `attempt` up to `REDIAL_CAP`, never the long one.
fn ladder_pause(attempt: u32, rnd: u32) -> Duration {
    let shift = attempt.saturating_sub(1).min(MAX_SHIFT);
    let base_ms = (REDIAL_FIRST.as_millis() as u64).saturating_mul(1u64 << shift);
    with_extra(base_ms.min(REDIAL_CAP.as_millis() as u64), rnd)
}

/// `base_ms` plus a random addition of no more than a quarter of it.
fn with_extra(base_ms: u64, rnd: u32) -> Duration {
    let extra_ms = base_ms / 4 * u64::from(rnd) / u64::from(u32::MAX);
    Duration::from_millis(base_ms + extra_ms)
}

/// A loud line — on the first three attempts and on powers of two, quieter after that.
pub(super) fn is_loud(attempt: u32) -> bool {
    attempt <= 3 || attempt.is_power_of_two()
}

/// State of one not-yet-connected id: idle (left by `found`, or by `wake_idle` after a denial is lifted), dial in
/// progress, or waiting until a deadline.
#[derive(Debug, Clone, Copy, Default)]
enum DialState {
    #[default]
    Idle,
    Dialing,
    Waiting(Instant),
}

impl DialState {
    /// Wait deadline of the `Waiting` state; the other states have no deadline.
    fn due(self) -> Option<Instant> {
        match self {
            DialState::Waiting(at) => Some(at),
            DialState::Idle | DialState::Dialing => None,
        }
    }
}

/// The last known address, consecutive failures and the state of one id.
#[derive(Debug, Default)]
struct Peer {
    addr: Option<PeerAddr>,
    attempts: u32,
    state: DialState,
    /// When the last counter-dial (`incoming_failed`) was allowed.
    last_counter: Option<Instant>,
    /// Counter-dials allowed in the current series without a success; a series is capped by `COUNTER_BURST`
    /// and expires `REDIAL_LONG` after the last counter-dial.
    counters: u32,
    /// The current dial was started by a counter-dial; cleared by any outcome.
    counter_dial: bool,
    /// The answers of the member in the current series of failures.
    series: failure::Series,
    /// Wake-ups by `hello` and the gap between them.
    heard: heard::HeardGap,
}

/// Decides whether to dial `addr` right now: the id is new and idle, or it is waiting and the address changed (compared
/// with the old address in `peer`, before the caller updates it). A dial is already going its own way — the address
/// will be taken by the next retry; waiting with the same address — the schedule isn't disturbed.
fn should_dial(peer: &Peer, addr: &PeerAddr) -> bool {
    match peer.state {
        DialState::Idle => true,
        DialState::Dialing => false,
        DialState::Waiting(_) => peer.addr.as_ref() != Some(addr),
    }
}

/// Redialing of all known but not yet connected members — state per id.
#[derive(Default)]
pub(super) struct Redial {
    peers: HashMap<PeerId, Peer>,
}

impl Redial {
    /// Remembers the member's address. `Some` with the number of the upcoming attempt (as in `take_due`) —
    /// dial right now (`should_dial`). `None` — a dial is already going (the next retry
    /// will take the address), or it is waiting with the same address — the schedule isn't disturbed. Doesn't
    /// touch the state here: the caller starts the dial right away and advances it itself through `started`/`up`.
    pub(super) fn found(&mut self, addr: PeerAddr) -> Option<(PeerAddr, u32)> {
        let peer = self.peers.entry(addr.id).or_default();
        let fire = should_dial(peer, &addr);
        peer.addr = Some(addr.clone());
        if !fire {
            return None;
        }
        let next_attempt = peer.attempts + 1;
        Some((addr, next_attempt))
    }

    /// Whether the peer's current retry follows a counter-dial (the flag `failed` clears); no peer — `false`.
    pub(super) fn is_counter_dial(&self, id: PeerId) -> bool {
        self.peers.get(&id).is_some_and(|p| p.counter_dial)
    }

    /// Marks that the dial has started (after a successful `Members::try_begin_dial`).
    pub(super) fn started(&mut self, id: PeerId) {
        self.peers.entry(id).or_default().state = DialState::Dialing;
    }

    /// The member is confirmed: idle, failures to zero, the address stays (useful after a disconnect).
    pub(super) fn up(&mut self, id: PeerId) {
        let peer = self.peers.entry(id).or_default();
        peer.attempts = 0;
        peer.counters = 0;
        peer.last_counter = None;
        peer.counter_dial = false;
        peer.series = Default::default();
        peer.heard.reset();
        peer.state = DialState::Idle;
    }

    /// A dial attempt failed: failures plus one, wait until the next deadline. Returns the number
    /// of the failed attempt and the pause computed from it.
    /// `why` picks the ladder: see `Failure`.
    pub(super) fn failed(
        &mut self,
        id: PeerId,
        now: Instant,
        rnd: u32,
        why: Failure,
    ) -> (u32, Duration) {
        let peer = self.peers.entry(id).or_default();
        peer.attempts += 1;
        let attempt = peer.attempts;
        let counter = std::mem::take(&mut peer.counter_dial);
        peer.series.note(why);
        let answering = peer.series.is_answering();
        peer.heard.end_dial();
        let pause = match (why, counter) {
            (Failure::Unlisted, _) => ladder_pause(attempt, rnd),
            (_, true) => redial_pause(attempt, rnd).min(COUNTER_RETRY),
            (_, false) if why.is_alone() && answering => ladder_pause(attempt, rnd),
            (_, false) => redial_pause(attempt, rnd),
        };
        peer.state = DialState::Waiting(now + pause);
        (attempt, pause)
    }

    /// The member vanished: failures to zero (a new series), wait for the first attempt's pause; doesn't
    /// touch the address — if none is remembered, the next `take_due` builds `PeerAddr::new(id)`.
    /// Returns the computed pause.
    pub(super) fn down(&mut self, id: PeerId, now: Instant, rnd: u32) -> Duration {
        let peer = self.peers.entry(id).or_default();
        peer.attempts = 0;
        peer.counter_dial = false;
        peer.series = Default::default();
        peer.heard.reset();
        let pause = redial_pause(1, rnd);
        peer.state = DialState::Waiting(now + pause);
        pause
    }

    /// The member vanished because of a network change: the attempt is scheduled for `now` with no pause, failures to zero (the next
    /// failure is the ordinary first step `REDIAL_FIRST`). Returns `Duration::ZERO`.
    pub(super) fn down_now(&mut self, id: PeerId, now: Instant) -> Duration {
        let peer = self.peers.entry(id).or_default();
        peer.attempts = 0;
        peer.counter_dial = false;
        peer.series = Default::default();
        peer.heard.reset();
        peer.state = DialState::Waiting(now);
        Duration::ZERO
    }

    /// An incoming handshake from the peer failed while its retry is waiting: the attempt becomes due `now`;
    /// the failure count is kept, so a mutual refusal still climbs the ladder to `REDIAL_LONG`. At most
    /// `COUNTER_BURST` counter-dials in a row without a success (the series expires `REDIAL_LONG` after the last
    /// one). `false` (nothing changes) for any other state, an unknown id, a series that is used up, or when the
    /// previous counter-dial was less than `REDIAL_FIRST` ago.
    pub(super) fn incoming_failed(&mut self, id: PeerId, now: Instant) -> bool {
        let Some(peer) = self.peers.get_mut(&id) else {
            return false;
        };
        let DialState::Waiting(at) = peer.state else {
            return false;
        };
        if peer.last_counter.is_some_and(|t| now >= t + REDIAL_LONG) {
            peer.counters = 0;
        }
        let recent = peer.last_counter.is_some_and(|t| now < t + REDIAL_FIRST);
        if at <= now || recent || peer.counters >= COUNTER_BURST {
            return false;
        }
        peer.counters += 1;
        peer.state = DialState::Waiting(now);
        peer.last_counter = Some(now);
        peer.counter_dial = true;
        true
    }

    /// We refused the peer: idle until `wake_idle` if access still denies it, due now if it already lets it in;
    /// the ladder is reset.
    pub(super) fn refused_by_us(&mut self, id: PeerId, now: Instant, allowed: bool) {
        if allowed {
            self.down_now(id, now);
            return;
        }
        self.up(id);
    }

    /// Moves every idle id for which `wake` holds to "due now"; failures and address stay. Waiting and
    /// dialing ids are skipped (the predicate isn't asked). Returns the woken ids.
    pub(super) fn wake_idle(&mut self, now: Instant, wake: impl Fn(PeerId) -> bool) -> Vec<PeerId> {
        let mut woken = Vec::new();
        for (&id, peer) in self.peers.iter_mut() {
            if matches!(peer.state, DialState::Idle) && wake(id) {
                peer.state = DialState::Waiting(now);
                woken.push(id);
            }
        }
        woken
    }

    /// Moves every waiting id whose deadline is still ahead to "due now"; failures and address stay. Idle and
    /// dialing ids are skipped. Returns the woken ids.
    pub(super) fn wake_waiting(&mut self, now: Instant) -> Vec<PeerId> {
        let mut woken = Vec::new();
        for (&id, peer) in self.peers.iter_mut() {
            if matches!(peer.state, DialState::Waiting(at) if at > now) {
                peer.state = DialState::Waiting(now);
                woken.push(id);
            }
        }
        woken
    }

    /// Forgets members cut by the prune: entries go away, dialing them stops.
    pub(super) fn forget(&mut self, ids: &HashSet<PeerId>) {
        self.peers.retain(|id, _| !ids.contains(id));
    }

    /// The nearest deadline by which at least one waiting id matures; no waiting ids — `None`.
    pub(super) fn next_due(&self) -> Option<Instant> {
        self.peers.values().filter_map(|p| p.state.due()).min()
    }

    /// All ids whose deadline has come: moves them to "dial in progress", hands out the address (remembered, or
    /// a bare `PeerAddr::new(id)` if the member was only incoming) and the number of the upcoming
    /// attempt.
    pub(super) fn take_due(&mut self, now: Instant) -> Vec<(PeerAddr, u32)> {
        let mut due = Vec::new();
        for (&id, peer) in self.peers.iter_mut() {
            let Some(when) = peer.state.due() else {
                continue;
            };
            if when > now {
                continue;
            }
            let attempt = peer.attempts + 1;
            let addr = peer.addr.clone().unwrap_or_else(|| PeerAddr::new(id));
            peer.state = DialState::Dialing;
            due.push((addr, attempt));
        }
        due
    }
}

#[path = "redial_failure.rs"]
mod failure;
pub(super) use failure::Failure;

#[path = "redial_heard.rs"]
mod heard;

#[cfg(test)]
#[path = "redial_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "redial_forget_tests.rs"]
mod forget_tests;

#[cfg(test)]
#[path = "redial_wake_tests.rs"]
mod wake_tests;

#[cfg(test)]
#[path = "redial_incoming_tests.rs"]
mod incoming_tests;

#[cfg(test)]
#[path = "redial_own_refusal_tests.rs"]
mod own_refusal_tests;
