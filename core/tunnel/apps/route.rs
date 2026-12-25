//! The routing decision per session and the file the list comes from.

use std::collections::HashSet;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError, RwLock, RwLockReadGuard};

use tun2proxy::{Proto, SessionRouter, UserKey};

use super::AppList;

/// The login that tells the node to take the connection out directly, bypassing the exits.
const DIRECT_LOGIN: &str = "direct";

/// Finds the program behind a connection.
pub(crate) trait OwnerLookup: Send + Sync {
    /// The full path of the executable that owns the local end `src`, if it can be found.
    fn image_of(&self, src: SocketAddr, proto: Proto) -> Option<String>;
}

/// The list the router reads for every new session. The service replaces its content while the tunnel runs.
pub(crate) type LiveList = Arc<RwLock<AppList>>;

/// A shared list that starts as `list`.
pub(crate) fn live(list: AppList) -> LiveList {
    Arc::new(RwLock::new(list))
}

/// A copy of the current list. A poisoned lock still gives its last value.
pub(crate) fn snapshot(list: &LiveList) -> AppList {
    list.read().unwrap_or_else(PoisonError::into_inner).clone()
}

/// Puts `list` in place of the content of `live`. A poisoned lock still takes it.
pub(crate) fn replace(live: &LiveList, list: AppList) {
    *live.write().unwrap_or_else(PoisonError::into_inner) = list;
}

/// Called with the full path of a chosen program the first time one of its connections reaches the router.
pub(crate) type Met = Arc<dyn Fn(&str) + Send + Sync>;

/// A `Met` that does nothing.
pub(crate) fn unmet() -> Met {
    Arc::new(|_| {})
}

/// Sends the chosen applications to the mesh (no login) and everything else out directly (the `direct` login).
pub(crate) struct AppRouter<L> {
    list: LiveList,
    owners: L,
    met: Met,
    met_paths: Mutex<HashSet<String>>,
}

impl<L: OwnerLookup> AppRouter<L> {
    pub(crate) fn new(list: LiveList, owners: L) -> Self {
        Self {
            list,
            owners,
            met: unmet(),
            met_paths: Mutex::new(HashSet::new()),
        }
    }

    /// The router that calls `met` for each chosen program once.
    pub(crate) fn meeting(self, met: Met) -> Self {
        Self { met, ..self }
    }

    fn list(&self) -> RwLockReadGuard<'_, AppList> {
        self.list.read().unwrap_or_else(PoisonError::into_inner)
    }

    /// Calls `met` for `path` unless it was called for that path before.
    fn meet(&self, path: &str) {
        let first = self
            .met_paths
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(path.to_string());
        if first {
            (self.met)(path);
        }
    }
}

impl<L: OwnerLookup> SessionRouter for AppRouter<L> {
    fn credentials(&self, src: SocketAddr, proto: Proto) -> Option<UserKey> {
        if self.list().is_empty() {
            return None;
        }
        let image = self.owners.image_of(src, proto);
        // The list may become empty while the owner is searched: read it again after the search.
        let list = self.list();
        if list.is_empty() {
            return None;
        }
        let chosen = image.filter(|image| list.sends(image));
        drop(list);
        let Some(path) = chosen else {
            return Some(UserKey::new(DIRECT_LOGIN, ""));
        };
        self.meet(&path);
        None
    }
}

/// The list from its file; a file that cannot be read is an error (the helper does not start rather than send everything).
pub(crate) fn load(path: &Path) -> anyhow::Result<AppList> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(AppList::parse(&text)),
        Err(e) => Err(anyhow::anyhow!("cannot read the application list: {e}")),
    }
}
