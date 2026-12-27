//! Dial slots: how many dials of the node run at once.

use crate::transport::net::error::{NetError, NetResult};
use std::sync::Arc;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

/// How many dials run at once (fewer than the 16 slots of the townjump server queue).
pub(super) const DIAL_SLOTS: usize = 8;

/// The dial slots of one node.
pub(super) struct DialSlots {
    normal: Arc<Semaphore>,
}

/// The slot of one dial. Clones share it; it is free when the last clone is dropped.
#[derive(Clone)]
pub(super) struct DialSlot {
    _permit: Arc<OwnedSemaphorePermit>,
}

impl DialSlots {
    pub(super) fn new(normal: usize) -> Self {
        let normal = Arc::new(Semaphore::new(normal));
        DialSlots { normal }
    }

    /// Waits for a slot.
    pub(super) async fn take(&self) -> NetResult<DialSlot> {
        let normal = self.normal.clone();
        let permit = normal.acquire_owned().await.map_err(|_| NetError::Closed)?;
        Ok(DialSlot {
            _permit: Arc::new(permit),
        })
    }

    #[cfg(test)]
    pub(super) fn free(&self) -> usize {
        self.normal.available_permits()
    }
}

impl Default for DialSlots {
    fn default() -> Self {
        DialSlots::new(DIAL_SLOTS)
    }
}
