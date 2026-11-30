//! Registry of sync backends by the names from the `[net]` settings; an unknown name gives `Config`.

use crate::transport::net::error::{NetError, NetResult};
use crate::transport::net::sync_backend::{SyncBackend, SyncCtor, SyncCtx};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Choice from the settings: names in priority order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NetChoice {
    pub transports: Vec<String>,
    pub discovery: Vec<String>,
    pub sync: String,
}

impl Default for NetChoice {
    fn default() -> Self {
        let owned_names = |v: &[&str]| v.iter().map(|s| s.to_string()).collect();
        NetChoice {
            transports: owned_names(&["hyper"]),
            discovery: owned_names(&["invite", "cache", "hyperdht"]),
            sync: "mesh".to_string(),
        }
    }
}

#[derive(Default)]
pub struct Registry {
    sync: BTreeMap<&'static str, SyncCtor>,
}

impl Registry {
    pub fn new() -> Self {
        Self::default()
    }

    /// A taken name is a code error: `panic!`.
    pub fn add_sync(&mut self, name: &'static str, ctor: SyncCtor) {
        let old = self.sync.insert(name, ctor);
        assert!(old.is_none(), "sync \"{name}\" is already added");
    }

    /// An unknown name gives `Config` listing the registered ones.
    pub async fn open_sync(
        &self,
        choice: &NetChoice,
        ctx: SyncCtx,
    ) -> NetResult<Arc<dyn SyncBackend>> {
        let name = choice.sync.as_str();
        let Some(ctor) = self.sync.get(name) else {
            let msg = format!(
                "sync \"{name}\" is not registered; available: {}",
                joined_names(&self.sync)
            );
            return Err(NetError::Config(msg));
        };
        ctor(ctx).await
    }
}

/// "a, b" in alphabetical order, or "none".
fn joined_names<V>(m: &BTreeMap<&'static str, V>) -> String {
    let all: Vec<&str> = m.keys().copied().collect();
    if all.is_empty() {
        return "none".to_string();
    }
    all.join(", ")
}

#[cfg(test)]
#[path = "registry_slot_tests.rs"]
mod slot_tests;
