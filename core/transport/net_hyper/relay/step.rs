//! What the relay host does next, from what it has done so far and what the relay offers now.

use crate::transport::net_hyper::relay::served::{Offer, RelayLoad};
use crate::transport::net_hyper::relay::RelayAdvert;
use std::time::{Duration, Instant};
use townjump_dht::NodeMode;

/// How long a running relay may stay without a conclusive reachability reading before it is closed.
pub(crate) const REACH_GRACE: Duration = Duration::from_secs(90);
/// How long after closing an unreachable relay the next one may start.
pub(crate) const RELAY_RETRY: Duration = Duration::from_secs(600);

/// A relay is tried by every node that adapts its mode to the network, and by public (not firewalled)
/// persistent nodes; whether the relay is fit to serve is judged by its own reachability reading.
pub(crate) fn relay_wanted(mode: &NodeMode) -> bool {
    mode.adaptive || (mode.persistent && !mode.firewalled)
}

/// What the host does next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HostStep {
    Start,
    Advertise(RelayAdvert),
    Retract,
    Restart,
    Stay,
}

/// What the host has done so far: the relay starts, is announced once its reachability is known, and is closed
/// when it is unfit or shows nothing in time.
#[derive(Debug, Default)]
pub(crate) struct HostState {
    running: bool,
    advertised: Option<RelayAdvert>,
    /// When the wait for a reading began: the start of the relay or the loss of the offer.
    since: Option<Instant>,
    /// No new relay starts before this moment.
    retry_at: Option<Instant>,
    /// Pairings matched as of the previous tick.
    matched: u64,
}

impl HostState {
    pub(crate) fn step(&self, wanted: bool, offer: Offer, now: Instant) -> HostStep {
        match (self.running, wanted, self.advertised, offer) {
            (false, true, ..) => self.start_or_wait(now),
            (true, _, _, Offer::Unfit) => HostStep::Restart,
            (true, true, prev, Offer::Serve(s)) if prev != Some(s) => HostStep::Advertise(s),
            (true, true, Some(_), Offer::Wait) | (true, false, Some(_), _) => HostStep::Retract,
            (true, true, None, Offer::Wait) if self.grace_over(now) => HostStep::Restart,
            _ => HostStep::Stay,
        }
    }

    fn start_or_wait(&self, now: Instant) -> HostStep {
        match self.retry_at {
            Some(at) if now < at => HostStep::Stay,
            _ => HostStep::Start,
        }
    }

    fn grace_over(&self, now: Instant) -> bool {
        self.since
            .is_some_and(|since| now.saturating_duration_since(since) >= REACH_GRACE)
    }

    pub(crate) fn started(&mut self, now: Instant) {
        self.running = true;
        self.since = Some(now);
    }

    pub(crate) fn advertised(&mut self, advert: Option<RelayAdvert>, now: Instant) {
        self.advertised = advert;
        self.since = Some(now);
    }

    /// Whether the relay carries another pair: a session is open, or a pairing was matched since the previous
    /// reading. `None` (no relay) is never serving. A pair that came and went between two ticks still counts
    /// for the whole period of the next one.
    pub(crate) fn serving(&mut self, load: Option<RelayLoad>) -> bool {
        let Some(load) = load else {
            self.matched = 0;
            return false;
        };
        let grew = load.pairings_matched > self.matched;
        self.matched = load.pairings_matched;
        load.sessions_active > 0 || grew
    }

    pub(crate) fn stopped(&mut self, now: Instant) {
        *self = Self {
            retry_at: Some(now + RELAY_RETRY),
            ..Self::default()
        };
    }
}
