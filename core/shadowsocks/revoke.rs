//! Open connections by key name. A key that leaves the file closes its connections.

use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use portable_atomic::AtomicU64;
use tokio::task::AbortHandle;

use super::server::Shared;

/// How often the key file is checked.
pub(super) const SWEEP_EVERY: Duration = Duration::from_secs(5);

#[derive(Default)]
pub(super) struct Registry {
    next: AtomicU64,
    open: Mutex<HashMap<u64, (String, AbortHandle)>>,
}

/// Keeps a connection in the registry. Dropping it removes the entry and ends the task.
pub(super) struct Entry {
    registry: Arc<Registry>,
    id: u64,
    task: AbortHandle,
}

impl Registry {
    pub fn add(self: &Arc<Self>, name: &str, task: AbortHandle) -> Entry {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        self.map().insert(id, (name.to_string(), task.clone()));
        Entry {
            registry: self.clone(),
            id,
            task,
        }
    }

    fn map(&self) -> std::sync::MutexGuard<'_, HashMap<u64, (String, AbortHandle)>> {
        self.open.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// End the connections of every name that is not in `names`. Returns their count.
    pub fn drop_revoked(&self, names: &[String]) -> usize {
        let map = self.map();
        let gone = map.values().filter(|(name, _)| !names.contains(name));
        gone.map(|(_, task)| task.abort()).count()
    }
}

impl Drop for Entry {
    fn drop(&mut self) {
        self.registry.map().remove(&self.id);
        self.task.abort();
    }
}

/// Check the key file every 5 seconds. Runs until the server ends.
pub(super) async fn watch(shared: Arc<Shared>) {
    let mut tick = tokio::time::interval(SWEEP_EVERY);
    loop {
        tick.tick().await;
        shared.sweep();
    }
}
