//! What a failed phase of a dial reached: whether the member answered.
//!
//! The holepunch filter of the DHT library sees the member after its first answer, so it marks that moment and
//! always lets the punch go on. The limit of this measure: a failed key lookup and a failed handshake read the
//! same, "no answer from the member", and so does a refusal inside the first answer of the member.

use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tokio::time::Instant;
use townjump_dht::{ConnectOpts, HolepunchFilter};

/// One phase of one dial. A clone shares the record.
#[derive(Clone, Default)]
pub(super) struct Stage {
    answered: Arc<OnceLock<Duration>>,
}

impl Stage {
    /// The filter for the dial of this phase. It keeps the time from this call to the first call of the filter.
    pub(super) fn filter(&self) -> HolepunchFilter {
        let answered = self.answered.clone();
        let started = Instant::now();
        Arc::new(move |_| {
            let _ = answered.set(started.elapsed());
            true
        })
    }

    pub(super) fn outcome(&self) -> String {
        match self.answered.get() {
            None => "no answer from the member".to_string(),
            Some(after) => format!("the member answered in {} ms, no path", after.as_millis()),
        }
    }
}

// A dial on the loopback finds an open member and never calls the filter. Under this test lever the filter of
// the options is called as soon as they exist.
#[cfg(test)]
tokio::task_local! {
    pub(super) static MEMBER_ANSWERS: ();
}

#[cfg(test)]
pub(super) fn rehearse(opts: &ConnectOpts) {
    let asked = MEMBER_ANSWERS.try_with(|_| ()).is_ok();
    if let (true, Some(filter)) = (asked, &opts.holepunch) {
        filter(&townjump_dht::HolepunchInfo {
            remote_firewall: 0,
            local_firewall: 0,
            remote_addresses: Vec::new(),
            local_addresses: Vec::new(),
        });
    }
}

#[cfg(not(test))]
pub(super) fn rehearse(_opts: &ConnectOpts) {}

#[cfg(test)]
#[path = "dial_stages_tests.rs"]
mod tests;
