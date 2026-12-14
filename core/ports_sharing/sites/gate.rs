//! The number of name lookups that run at one time in the process.
//!
//! What it does: gives a place to a lookup and takes it back when the lookup itself ends. A system lookup
//! keeps a blocking thread after the deadline, and the process has a fixed set of such threads that the
//! web page and the shared data use too. The places keep the lookups from using all of them.
//! What it does not do: it does not count open connections and does not know the table.

use std::sync::{Arc, OnceLock};

use tokio::sync::{OwnedSemaphorePermit, Semaphore};

/// Lookups at one time in the process.
pub(crate) const MAX_LOOKUPS: usize = 32;

/// The places for lookups. A clone shares the same places.
#[derive(Clone)]
pub(crate) struct LookupGate(Arc<Semaphore>);

/// A place of one lookup; dropping it frees the place.
pub(crate) type LookupPlace = OwnedSemaphorePermit;

impl LookupGate {
    /// A gate with `places` places.
    pub(crate) fn new(places: usize) -> LookupGate {
        LookupGate(Arc::new(Semaphore::new(places)))
    }

    /// The gate of the process: all networks of the node share it.
    pub(crate) fn shared() -> LookupGate {
        static GATE: OnceLock<LookupGate> = OnceLock::new();
        GATE.get_or_init(|| LookupGate::new(MAX_LOOKUPS)).clone()
    }

    /// A place now, or `None` when all places are in use.
    pub(crate) fn try_take(&self) -> Option<LookupPlace> {
        self.0.clone().try_acquire_owned().ok()
    }

    /// Waits for a place.
    pub(crate) async fn take(&self) -> LookupPlace {
        let place = self.0.clone().acquire_owned().await;
        place.expect("the gate is never closed")
    }
}
