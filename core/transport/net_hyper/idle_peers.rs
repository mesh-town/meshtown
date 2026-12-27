//! Which sessions of a node said that the node is idle, and the silence limit that follows from it.
//! An idle node answers rarely, so the streams to it must repeat packets for longer before they give up.
//! The limit is per node: the first idle session of a node sets it, the last one to leave removes it.

use crate::transport::net::id::PeerId;
use crate::transport::net::idle::IDLE_DEAD_AFTER;
use crate::transport::net_hyper::table::SessionKey;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

/// How long the streams to a node repeat packets without an answer. `None` — the rule of the library.
pub trait SilenceLimits: Send + Sync {
    fn set_silence_limit(&self, peer: PeerId, limit: Option<Duration>);
}

type ByPeer = HashMap<PeerId, HashSet<SessionKey>>;

/// The idle sessions of each node. The library is called under the lock, so an old value
/// cannot arrive after a new one.
#[derive(Default)]
pub struct IdlePeers {
    limits: Option<Arc<dyn SilenceLimits>>,
    sessions: Mutex<ByPeer>,
}

impl IdlePeers {
    pub fn new(limits: Arc<dyn SilenceLimits>) -> Self {
        Self {
            limits: Some(limits),
            sessions: Mutex::default(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, ByPeer> {
        self.sessions.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn tell(&self, peer: PeerId, limit: Option<Duration>) {
        if let Some(limits) = &self.limits {
            limits.set_silence_limit(peer, limit);
        }
    }

    pub fn set(&self, key: SessionKey, idle: bool) {
        match idle {
            true => self.add(key),
            false => self.forget(key),
        }
    }

    fn add(&self, key: SessionKey) {
        let mut sessions = self.lock();
        let of_peer = sessions.entry(key.peer).or_default();
        let first = of_peer.is_empty();
        of_peer.insert(key);
        if first {
            self.tell(key.peer, Some(IDLE_DEAD_AFTER));
        }
    }

    fn forget(&self, key: SessionKey) {
        let mut sessions = self.lock();
        let Some(of_peer) = sessions.get_mut(&key.peer) else {
            return;
        };
        of_peer.remove(&key);
        if of_peer.is_empty() {
            sessions.remove(&key.peer);
            self.tell(key.peer, None);
        }
    }

    /// Removes the limit of every node.
    pub fn clear(&self) {
        let mut sessions = self.lock();
        for (peer, _) in sessions.drain() {
            self.tell(peer, None);
        }
    }
}

#[cfg(test)]
#[path = "idle_peers_tests.rs"]
pub(crate) mod tests;
