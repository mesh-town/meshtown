//! Wake-ups of the node's main loop: which of the ten `select!` branches fired. The branches only
//! hand out `Wake`; handling is in `LoopState::dispatch_wake` (`event_loop.rs`).

use crate::members::membership::MemberEvent;
use crate::transport::net::beat_wait::BeatWait;
use crate::transport::net::PeerAddr;
use tokio::sync::mpsc;
use tokio::time::{Instant, Interval};

use crate::node::dial::{self, DialFailed};

/// What woke the loop.
pub(super) enum Wake {
    Found(PeerAddr),
    Member(MemberEvent),
    Failed(DialFailed),
    RedialDue,
    /// The access view lets in a node it denied before.
    Allowed,
    /// A relay of a member serves: a new key, a record back after a tombstone, or a record written again.
    RelayAdded,
    /// The short id of the author of a `hello`.
    Heard(String),
    HelloTick,
    StatusTick,
    PruneTick,
    /// A branch fired, nothing to do (a closed dial failure channel doesn't stop the loop).
    Idle,
    /// The channel of discovered addresses or member events is closed: the loop ends.
    Closed,
}

/// The `hello` period. In idle mode `hello` goes out on the common beat.
pub(super) struct HelloTimer {
    interval: Interval,
    wait: BeatWait,
}

impl HelloTimer {
    pub(super) fn new(interval: Interval) -> HelloTimer {
        HelloTimer {
            interval,
            wait: BeatWait::process(),
        }
    }

    /// Cancel safe.
    async fn due(&mut self) {
        let interval = &mut self.interval;
        let tick = async {
            interval.tick().await;
        };
        self.wait.due(tick).await;
    }
}

/// Wake-up sources of the loop: six channels and three timers.
pub(super) struct Wakers {
    pub(super) found_rx: mpsc::Receiver<PeerAddr>,
    pub(super) events_rx: mpsc::UnboundedReceiver<MemberEvent>,
    pub(super) failed_rx: mpsc::UnboundedReceiver<DialFailed>,
    pub(super) allowed_rx: tokio::sync::watch::Receiver<u64>,
    pub(super) relays_rx: tokio::sync::watch::Receiver<u64>,
    pub(super) heard_rx: mpsc::Receiver<String>,
    pub(super) hello: HelloTimer,
    pub(super) status_interval: Interval,
    pub(super) prune_interval: Interval,
}

impl Wakers {
    /// Waits for the first branch that fires; `due` is the time of the nearest dial retry.
    pub(super) async fn next(&mut self, due: Option<Instant>) -> Wake {
        tokio::select! {
            addr = self.found_rx.recv() => found_wake(addr),
            event = self.events_rx.recv() => member_wake(event),
            failed = self.failed_rx.recv() => failed_wake(failed),
            _ = dial::sleep_until_due(due) => Wake::RedialDue,
            Ok(()) = self.allowed_rx.changed() => Wake::Allowed,
            Ok(()) = self.relays_rx.changed() => Wake::RelayAdded,
            Some(short) = self.heard_rx.recv() => Wake::Heard(short),
            _ = self.hello.due() => Wake::HelloTick,
            _ = self.status_interval.tick() => Wake::StatusTick,
            _ = self.prune_interval.tick() => Wake::PruneTick,
        }
    }
}

pub(super) fn found_wake(addr: Option<PeerAddr>) -> Wake {
    addr.map_or(Wake::Closed, Wake::Found)
}

pub(super) fn member_wake(event: Option<MemberEvent>) -> Wake {
    event.map_or(Wake::Closed, Wake::Member)
}

/// A closed failure channel does not stop the loop.
pub(super) fn failed_wake(failed: Option<DialFailed>) -> Wake {
    failed.map_or(Wake::Idle, Wake::Failed)
}

#[cfg(test)]
#[path = "event_loop_wake_tests.rs"]
mod tests;
