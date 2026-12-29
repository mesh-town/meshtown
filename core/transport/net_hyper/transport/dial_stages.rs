//! What a phase of a dial reached: whether the member answered, and whether the punch to it can be slow.
//!
//! The holepunch filter of the DHT library sees the member after its first answer, so it marks that moment and
//! always lets the punch go on. A punch is slow when one of the two NATs is random or not known yet: the sides
//! then try many ports. The limit of this measure: a failed key lookup and a failed handshake read the
//! same, "no answer from the member", and so does a refusal inside the first answer of the member.
//!
//! A dial that has a relay asks the punch book before a slow punch. A refused punch leaves the dial on the relay.
//! A dial runs one slow punch. The direct phase of a dial that has a relay punches no NAT that is known to be
//! random, except the NAT of the member when this node is reachable from outside: the first packet of the
//! member then opens the path. When the filter of the direct phase refuses a slow punch, it also gives the sign
//! to hand the dial over to the relay phase.

use super::punch_book::{PunchBook, Ticket};
use crate::transport::net::id::PeerId;
use crate::transport::net::idle;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Duration;
use tokio::sync::Notify;
use tokio::time::Instant;
use townjump_dht::{ConnectOpts, HolepunchFilter, HolepunchInfo};

// NAT kinds of `HolepunchInfo` that keep one port for every destination. The DHT library does not export them.
const FIREWALL_OPEN: u64 = 1;
const FIREWALL_CONSISTENT: u64 = 2;
const FIREWALL_RANDOM: u64 = 3;

/// Whether the punch between these two NAT kinds can take much longer than a normal dial.
fn is_slow(remote: u64, local: u64) -> bool {
    let lasting = |kind| matches!(kind, FIREWALL_OPEN | FIREWALL_CONSISTENT);
    !(lasting(remote) && lasting(local))
}

/// The first answer of the member.
struct Answer {
    after: Duration,
    slow: bool,
}

/// The sign of a direct phase that leaves the slow punch to the relay phase.
#[derive(Default)]
struct Handover {
    given: AtomicBool,
    /// Keeps the sign until the dial waits for it.
    sign: Notify,
}

impl Handover {
    fn give(&self) {
        self.given.store(true, Relaxed);
        self.sign.notify_one();
    }
}

/// The book and the member of a dial that has a relay.
#[derive(Clone)]
struct Punch {
    book: Arc<PunchBook>,
    to: PeerId,
    /// `Some` in the direct phase.
    handover: Option<Arc<Handover>>,
    /// This node is reachable from outside. Only the direct phase reads it.
    reachable: bool,
}

impl Punch {
    /// Two lasting NATs punch at once. Any other punch needs a ticket of the book, and `seat` keeps it. The
    /// direct phase has no such punch from a random NAT, none to a random NAT unless this node is reachable,
    /// and none with `left`.
    fn allows(
        &self,
        info: &HolepunchInfo,
        idle: bool,
        seat: &Mutex<Option<Ticket>>,
        left: bool,
    ) -> bool {
        if !is_slow(info.remote_firewall, info.local_firewall) {
            return true;
        }
        let random = [info.remote_firewall, info.local_firewall].contains(&FIREWALL_RANDOM);
        let barred = left || (self.handover.is_some() && self.hands_over(info));
        let mut seat = seat.lock().unwrap_or_else(PoisonError::into_inner);
        let kept = seat.take();
        if !barred {
            *seat = kept.or_else(|| self.book.ask(self.to, random, idle, Instant::now()));
        }
        let allowed = seat.is_some();
        if let Some(handover) = self.handover.as_ref().filter(|_| !allowed) {
            handover.give();
        }
        allowed
    }

    /// Whether the direct phase leaves a punch between these two NAT kinds to the relay phase at once.
    fn hands_over(&self, info: &HolepunchInfo) -> bool {
        let remote = info.remote_firewall == FIREWALL_RANDOM && !self.reachable;
        remote || info.local_firewall == FIREWALL_RANDOM
    }
}

/// One phase of one dial. A clone shares the record.
#[derive(Clone, Default)]
pub(super) struct Stage {
    answered: Arc<OnceLock<Answer>>,
    /// The last call of the filter refused the punch.
    refused: Arc<AtomicBool>,
    /// Set when the relay phase takes over the slow punch.
    left: Arc<AtomicBool>,
    /// `None` for a dial without a relay: the punch is then the only path.
    punch: Option<Punch>,
}

impl Stage {
    /// The relay phase of a dial to `to`.
    pub(super) fn relayed(book: Arc<PunchBook>, to: PeerId) -> Self {
        Stage::with_relay(book, to, None, false)
    }

    /// The direct phase of a dial to `to` that has a relay.
    pub(super) fn relayed_direct(book: Arc<PunchBook>, to: PeerId, reachable: bool) -> Self {
        Stage::with_relay(book, to, Some(Arc::default()), reachable)
    }

    fn with_relay(
        book: Arc<PunchBook>,
        to: PeerId,
        handover: Option<Arc<Handover>>,
        reachable: bool,
    ) -> Self {
        let punch = Some(Punch {
            book,
            to,
            handover,
            reachable,
        });
        Stage {
            punch,
            ..Default::default()
        }
    }

    fn handover(&self) -> Option<&Handover> {
        self.punch.as_ref()?.handover.as_deref()
    }

    /// Ends when this phase gives the sign. A phase that is not direct never does.
    pub(super) async fn handed_over(&self) {
        match self.handover() {
            Some(handover) => handover.sign.notified().await,
            None => std::future::pending().await,
        }
    }

    /// Whether the sign is given. It does not take the sign from `handed_over`.
    pub(super) fn is_handed_over(&self) -> bool {
        self.handover().is_some_and(|h| h.given.load(Relaxed))
    }

    /// The filter for the dial of this phase. It keeps the first call: its time from this call, and the NAT kinds.
    pub(super) fn filter(&self) -> HolepunchFilter {
        self.filter_when(|| idle::process().is_on())
    }

    /// The ticket lives in the filter: the library drops the filter when the punch ends.
    fn filter_when(&self, idle: impl Fn() -> bool + Send + Sync + 'static) -> HolepunchFilter {
        let (answered, refused) = (self.answered.clone(), self.refused.clone());
        let (punch, left) = (self.punch.clone(), self.left.clone());
        let seat = Mutex::new(None);
        let started = Instant::now();
        Arc::new(move |info| {
            let after = started.elapsed();
            let allowed = punch
                .as_ref()
                .is_none_or(|p| p.allows(info, idle(), &seat, left.load(Relaxed)));
            refused.store(!allowed, Relaxed);
            let _ = answered.set(Answer {
                after,
                slow: is_slow(info.remote_firewall, info.local_firewall),
            });
            allowed
        })
    }

    /// The filter of this phase refuses every slow punch from now on.
    pub(super) fn leave_slow_punch(&self) {
        self.left.store(true, Relaxed);
    }

    pub(super) fn answered(&self) -> bool {
        self.answered.get().is_some()
    }

    /// The member answered and a punch that can be slow goes on.
    pub(super) fn slow_punch(&self) -> bool {
        let slow = self.answered.get().is_some_and(|answer| answer.slow);
        slow && !self.refused.load(Relaxed)
    }

    pub(super) fn outcome(&self) -> String {
        match self.answered.get() {
            None => "no answer from the member".to_string(),
            Some(Answer { after, .. }) => {
                format!("the member answered in {} ms, no path", after.as_millis())
            }
        }
    }
}

// A dial on the loopback finds an open member and never calls the filter. Under this test lever the filter of
// the options is called as soon as they exist, with `firewall` for both sides.
#[cfg(test)]
#[derive(Clone, Copy)]
pub(super) struct Rehearsal {
    pub(super) firewall: u64,
    /// The dial then never ends, as a punch that finds no path.
    pub(super) then_silent: bool,
}

#[cfg(test)]
tokio::task_local! {
    pub(super) static MEMBER_ANSWERS: Rehearsal;
    /// The NAT kind of this node in a rehearsal, when it is not the `firewall` of both sides.
    pub(super) static LOCAL_NAT: u64;
    /// How long the member of a rehearsal takes to answer; without it the answer is at once.
    pub(super) static ANSWERS_AFTER: Duration;
    /// What the filter answered to each rehearsal, in order.
    pub(super) static FILTER_SAID: Arc<Mutex<Vec<bool>>>;
}

#[cfg(test)]
pub(super) async fn rehearse(opts: &ConnectOpts) {
    let asked = MEMBER_ANSWERS.try_with(|r| *r).ok();
    if let (Some(rehearsal), Some(filter)) = (asked, &opts.holepunch) {
        if let Ok(after) = ANSWERS_AFTER.try_with(|after| *after) {
            tokio::time::sleep(after).await;
        }
        let allowed = filter(&HolepunchInfo {
            remote_firewall: rehearsal.firewall,
            local_firewall: LOCAL_NAT
                .try_with(|kind| *kind)
                .unwrap_or(rehearsal.firewall),
            remote_addresses: Vec::new(),
            local_addresses: Vec::new(),
        });
        let _ = FILTER_SAID.try_with(|said| {
            let mut said = said.lock().unwrap_or_else(PoisonError::into_inner);
            said.push(allowed);
        });
    }
    if asked.is_some_and(|r| r.then_silent) {
        std::future::pending::<()>().await;
    }
}

#[cfg(not(test))]
pub(super) fn rehearse(_opts: &ConnectOpts) -> std::future::Ready<()> {
    std::future::ready(())
}

#[cfg(test)]
#[path = "dial_stages_tests.rs"]
mod tests;
