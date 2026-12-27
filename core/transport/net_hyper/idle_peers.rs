//! Which sessions of a node said that the node is idle, which nodes can fall asleep without a notice, and the
//! silence limit that follows from both. Such a node answers rarely or not at all, so the streams to it must
//! repeat packets for longer before they give up.
//! The limit is per node: it stays while the node has an idle session or the sleeper mark.

use crate::node::output::{say, short_peer_id};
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

/// The idle sessions of each node and the sleeper marks.
#[derive(Default)]
struct Marks {
    sessions: HashMap<PeerId, HashSet<SessionKey>>,
    sleepers: HashSet<PeerId>,
}

impl Marks {
    /// The node needs the long limit.
    fn long(&self, peer: &PeerId) -> bool {
        self.sessions.contains_key(peer) || self.sleepers.contains(peer)
    }

    fn add(&mut self, key: SessionKey) {
        let of_peer = self.sessions.entry(key.peer).or_default();
        let first = of_peer.is_empty();
        of_peer.insert(key);
        if first {
            say("idle", format!("{}: idle", short_peer_id(&key.peer)));
        }
    }

    fn forget(&mut self, key: SessionKey) {
        let Some(of_peer) = self.sessions.get_mut(&key.peer) else {
            return;
        };
        of_peer.remove(&key);
        if of_peer.is_empty() {
            self.sessions.remove(&key.peer);
            say(
                "idle",
                format!("{}: no longer idle", short_peer_id(&key.peer)),
            );
        }
    }
}

/// The library is called under the lock, so an old value cannot arrive after a new one.
#[derive(Default)]
pub struct IdlePeers {
    limits: Option<Arc<dyn SilenceLimits>>,
    marks: Mutex<Marks>,
}

impl IdlePeers {
    pub fn new(limits: Arc<dyn SilenceLimits>) -> Self {
        Self {
            limits: Some(limits),
            marks: Mutex::default(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Marks> {
        self.marks.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn tell(&self, peer: PeerId, limit: Option<Duration>) {
        if let Some(limits) = &self.limits {
            limits.set_silence_limit(peer, limit);
        }
    }

    /// Changes the marks of `peer`; calls the library only if the limit of the node changes.
    fn change(&self, peer: PeerId, apply: impl FnOnce(&mut Marks)) {
        let mut marks = self.lock();
        let before = marks.long(&peer);
        apply(&mut marks);
        let after = marks.long(&peer);
        if before != after {
            self.tell(peer, after.then_some(IDLE_DEAD_AFTER));
        }
    }

    pub fn set(&self, key: SessionKey, idle: bool) {
        self.change(key.peer, |marks| match idle {
            true => marks.add(key),
            false => marks.forget(key),
        });
    }

    pub fn set_sleeper(&self, peer: PeerId, sleeper: bool) {
        self.change(peer, |marks| {
            match sleeper {
                true => marks.sleepers.insert(peer),
                false => marks.sleepers.remove(&peer),
            };
        });
    }

    /// Removes the limit of every node.
    pub fn clear(&self) {
        let mut marks = self.lock();
        let Marks {
            sessions,
            mut sleepers,
        } = std::mem::take(&mut *marks);
        sleepers.extend(sessions.into_keys());
        for peer in sleepers {
            self.tell(peer, None);
        }
    }
}

#[cfg(test)]
#[path = "idle_peers_tests.rs"]
pub(crate) mod tests;
