//! What a phase of a dial reached: whether the member answered, and whether the punch to it can be slow.
//!
//! The holepunch filter of the DHT library sees the member after its first answer, so it marks that moment and
//! always lets the punch go on. A punch is slow when one of the two NATs is random or not known yet: the sides
//! then try many ports. The limit of this measure: a failed key lookup and a failed handshake read the
//! same, "no answer from the member", and so does a refusal inside the first answer of the member.

use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tokio::time::Instant;
use townjump_dht::{ConnectOpts, HolepunchFilter};

// NAT kinds of `HolepunchInfo` that keep one port for every destination. The DHT library does not export them.
const FIREWALL_OPEN: u64 = 1;
const FIREWALL_CONSISTENT: u64 = 2;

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

/// One phase of one dial. A clone shares the record.
#[derive(Clone, Default)]
pub(super) struct Stage {
    answered: Arc<OnceLock<Answer>>,
}

impl Stage {
    /// The filter for the dial of this phase. It keeps the first call: its time from this call, and the NAT kinds.
    pub(super) fn filter(&self) -> HolepunchFilter {
        let answered = self.answered.clone();
        let started = Instant::now();
        Arc::new(move |info| {
            let _ = answered.set(Answer {
                after: started.elapsed(),
                slow: is_slow(info.remote_firewall, info.local_firewall),
            });
            true
        })
    }

    pub(super) fn answered(&self) -> bool {
        self.answered.get().is_some()
    }

    /// The member answered and the punch to it can be slow.
    pub(super) fn slow_punch(&self) -> bool {
        self.answered.get().is_some_and(|answer| answer.slow)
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
}

#[cfg(test)]
pub(super) fn rehearse(opts: &ConnectOpts) -> impl std::future::Future<Output = ()> {
    let asked = MEMBER_ANSWERS.try_with(|r| *r).ok();
    if let (Some(rehearsal), Some(filter)) = (asked, &opts.holepunch) {
        filter(&townjump_dht::HolepunchInfo {
            remote_firewall: rehearsal.firewall,
            local_firewall: rehearsal.firewall,
            remote_addresses: Vec::new(),
            local_addresses: Vec::new(),
        });
    }
    let silent = asked.is_some_and(|r| r.then_silent);
    async move {
        if silent {
            std::future::pending::<()>().await;
        }
    }
}

#[cfg(not(test))]
pub(super) fn rehearse(_opts: &ConnectOpts) -> std::future::Ready<()> {
    std::future::ready(())
}

#[cfg(test)]
#[path = "dial_stages_tests.rs"]
mod tests;
