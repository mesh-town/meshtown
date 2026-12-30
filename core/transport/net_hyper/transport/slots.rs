//! Dial slots: how many dials of the node run at once.
//!
//! A dial that has a relay can make two attempts at once for a short time, on one slot.
//!
//! A dial starts on a normal slot. A dial that waits for a slow punch moves to a slow slot, so the next dial
//! does not wait for it. The incoming queue of the townjump server has 16 slots, and it drops the connections of a
//! larger burst: both kinds together stay below that. There are only a few slow slots also because behind a
//! random NAT each punch opens up to 256 sockets.

use crate::transport::net::error::{NetError, NetResult};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tokio::time::timeout;

/// How many dials run on normal slots at once.
pub(super) const DIAL_SLOTS: usize = 8;
/// How many dials wait for a slow punch on slow slots at once.
pub(super) const SLOW_DIAL_SLOTS: usize = 4;
/// How long a dial waits for a normal slot at most. It is longer than the phases that keep a normal slot, a dial
/// with a relay included, so one round of dials ahead does not end the wait.
pub(super) const SLOT_WAIT: Duration = Duration::from_secs(15);

/// The dial slots of one node.
pub(super) struct DialSlots {
    normal: Arc<Semaphore>,
    slow: Arc<Semaphore>,
}

/// The slot of one dial. Clones share it; it is free when the last clone is dropped.
#[derive(Clone)]
pub(super) struct DialSlot {
    permit: Arc<Mutex<OwnedSemaphorePermit>>,
    slow: Arc<Semaphore>,
}

impl DialSlots {
    pub(super) fn new(normal: usize, slow: usize) -> Self {
        let normal = Arc::new(Semaphore::new(normal));
        let slow = Arc::new(Semaphore::new(slow));
        DialSlots { normal, slow }
    }

    /// Waits for a normal slot, at most `SLOT_WAIT`. The error says nothing about the member.
    pub(super) async fn take(&self) -> NetResult<DialSlot> {
        let normal = self.normal.clone();
        let Ok(permit) = timeout(SLOT_WAIT, normal.acquire_owned()).await else {
            let secs = SLOT_WAIT.as_secs();
            let text = anyhow::anyhow!("no free dial slot within {secs} s");
            return Err(NetError::Other(text));
        };
        Ok(self.slot(permit.map_err(|_| NetError::Closed)?))
    }

    fn slot(&self, permit: OwnedSemaphorePermit) -> DialSlot {
        DialSlot {
            permit: Arc::new(Mutex::new(permit)),
            slow: self.slow.clone(),
        }
    }

    /// A normal slot that is free now.
    #[cfg(test)]
    pub(super) fn take_now(&self) -> DialSlot {
        let permit = self.normal.clone().try_acquire_owned();
        self.slot(permit.expect("a free slot"))
    }

    /// How many normal slots are free.
    #[cfg(test)]
    pub(super) fn free(&self) -> usize {
        self.normal.available_permits()
    }

    /// How many slow slots are free.
    #[cfg(test)]
    pub(super) fn free_slow(&self) -> usize {
        self.slow.available_permits()
    }
}

impl DialSlot {
    /// Takes a free slow slot and gives the held one back. Without a free slow slot nothing changes.
    pub(super) fn move_to_slow(&self) {
        if let Ok(slow) = self.slow.clone().try_acquire_owned() {
            *self.permit.lock().unwrap_or_else(|e| e.into_inner()) = slow;
        }
    }
}

impl Default for DialSlots {
    fn default() -> Self {
        DialSlots::new(DIAL_SLOTS, SLOW_DIAL_SLOTS)
    }
}

#[cfg(test)]
#[path = "slots_tests.rs"]
mod tests;
