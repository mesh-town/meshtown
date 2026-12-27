//! Dial slots: how many dials of the node run at once.
//!
//! A dial starts on a normal slot. A dial that waits for a slow punch moves to a slow slot, so the next dial
//! does not wait for it. The incoming queue of the townjump server has 16 slots, and it drops the connections of a
//! larger burst: both kinds together stay below that. There are only a few slow slots also because behind a
//! random NAT each punch opens up to 256 sockets.

use crate::transport::net::error::{NetError, NetResult};
use std::sync::{Arc, Mutex};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

/// How many dials run on normal slots at once.
pub(super) const DIAL_SLOTS: usize = 8;
/// How many dials wait for a slow punch on slow slots at once.
pub(super) const SLOW_DIAL_SLOTS: usize = 4;

/// The dial slots of one node.
pub(super) struct DialSlots {
    normal: Arc<Semaphore>,
    slow: Arc<Semaphore>,
}

/// The slot of one dial. Clones share it; it is free when the last clone is dropped.
#[derive(Clone)]
pub(super) struct DialSlot {
    place: Arc<Mutex<Place>>,
    slow: Arc<Semaphore>,
}

/// The permit that a dial holds, and whether it is a slow one.
struct Place {
    _permit: OwnedSemaphorePermit,
    is_slow: bool,
}

impl DialSlots {
    pub(super) fn new(normal: usize, slow: usize) -> Self {
        let normal = Arc::new(Semaphore::new(normal));
        let slow = Arc::new(Semaphore::new(slow));
        DialSlots { normal, slow }
    }

    /// Waits for a normal slot.
    pub(super) async fn take(&self) -> NetResult<DialSlot> {
        let normal = self.normal.clone();
        let permit = normal.acquire_owned().await.map_err(|_| NetError::Closed)?;
        Ok(self.slot(permit))
    }

    fn slot(&self, permit: OwnedSemaphorePermit) -> DialSlot {
        let place = Place {
            _permit: permit,
            is_slow: false,
        };
        DialSlot {
            place: Arc::new(Mutex::new(place)),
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
    /// Takes a free slow slot and gives the normal one back. Without a free slow slot, or on a slow one
    /// already, nothing changes.
    pub(super) fn move_to_slow(&self) {
        let mut place = self.place.lock().unwrap_or_else(|e| e.into_inner());
        if place.is_slow {
            return;
        }
        let Ok(permit) = self.slow.clone().try_acquire_owned() else {
            return;
        };
        *place = Place {
            _permit: permit,
            is_slow: true,
        };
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
