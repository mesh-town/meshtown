//! The routing decision per session and the file the list comes from.

use std::net::SocketAddr;
use std::path::Path;

use tun2proxy::{Proto, SessionRouter, UserKey};

use super::AppList;

/// The login that tells the node to take the connection out directly, bypassing the exits.
const DIRECT_LOGIN: &str = "direct";

/// Finds the program behind a connection.
pub(crate) trait OwnerLookup: Send + Sync {
    /// The full path of the executable that owns the local end `src`, if it can be found.
    fn image_of(&self, src: SocketAddr, proto: Proto) -> Option<String>;
}

/// Sends the chosen applications to the mesh (no login) and everything else out directly (the `direct` login).
pub(crate) struct AppRouter<L> {
    list: AppList,
    owners: L,
}

impl<L: OwnerLookup> AppRouter<L> {
    pub(crate) fn new(list: AppList, owners: L) -> Self {
        Self { list, owners }
    }
}

impl<L: OwnerLookup> SessionRouter for AppRouter<L> {
    fn credentials(&self, src: SocketAddr, proto: Proto) -> Option<UserKey> {
        if self.list.is_empty() {
            return None;
        }
        let chosen = self
            .owners
            .image_of(src, proto)
            .is_some_and(|image| self.list.sends(&image));
        (!chosen).then(|| UserKey::new(DIRECT_LOGIN, ""))
    }
}

/// The list from its file; a file that cannot be read is an error (the helper does not start rather than send everything).
pub(crate) fn load(path: &Path) -> anyhow::Result<AppList> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(AppList::parse(&text)),
        Err(e) => Err(anyhow::anyhow!("cannot read the application list: {e}")),
    }
}
