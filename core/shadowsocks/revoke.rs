//! Open connections by key name. A key that leaves the file closes its connections.

use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use portable_atomic::AtomicU64;
use tokio::task::AbortHandle;

use super::cipher::KEY_LEN;
use super::keyring::Keys;
use super::server::ServerShared;

/// How often the key file is checked.
pub(super) const SWEEP_EVERY: Duration = Duration::from_secs(5);

#[derive(Default)]
pub(super) struct Registry {
    next: AtomicU64,
    open: Mutex<HashMap<u64, Open>>,
}

/// The name, the key and the town access of a connection. A key made again under the same name is another key; a
/// key with another town access is another key too.
type Open = (String, ([u8; KEY_LEN], bool), AbortHandle);

/// Keeps a connection in the registry. Dropping it removes the entry and ends the task.
pub(super) struct Entry {
    registry: Arc<Registry>,
    id: u64,
    task: AbortHandle,
}

impl Registry {
    pub fn add(
        self: &Arc<Self>,
        name: &str,
        key: ([u8; KEY_LEN], bool),
        task: AbortHandle,
    ) -> Entry {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        self.map().insert(id, (name.to_string(), key, task.clone()));
        Entry {
            registry: self.clone(),
            id,
            task,
        }
    }

    fn map(&self) -> std::sync::MutexGuard<'_, HashMap<u64, Open>> {
        self.open.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// End the connections whose name, key and town access are not in `keys`. Returns their count.
    pub fn drop_revoked(&self, keys: &Keys) -> usize {
        let map = self.map();
        let listed = |name: &String, (psk, member): &([u8; KEY_LEN], bool)| {
            let at = keys.names.iter().position(|n| n == name);
            at.is_some_and(|i| keys.psks[i] == *psk && keys.members[i] == *member)
        };
        let gone = map.values().filter(|(name, key, _)| !listed(name, key));
        gone.map(|(_, _, task)| task.abort()).count()
    }
}

impl Drop for Entry {
    fn drop(&mut self) {
        self.registry.map().remove(&self.id);
        self.task.abort();
    }
}

/// Check the key file every 5 seconds. Runs until the server ends.
pub(super) async fn watch(shared: Arc<ServerShared>) {
    let mut tick = tokio::time::interval(SWEEP_EVERY);
    loop {
        tick.tick().await;
        shared.sweep();
    }
}
