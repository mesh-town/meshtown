//! Session table: which session an incoming data stream belongs to.
//! The key includes the other side and whose number names the session, so another peer with the same
//! number does not end up in somebody else's session.
//! It also keeps the nodes that know the idle mode and the nodes that can fall asleep without a notice:
//! all sessions of a node read one mark.

use crate::transport::net::id::PeerId;
use crate::transport::net::stream::StreamPair;
use crate::transport::net_hyper::idle_peers::{IdlePeers, SilenceLimits};
use crate::transport::net_hyper::wire::{REFUSE_NO_SESSION, REFUSE_SESSION_CLOSED};
use portable_atomic::{AtomicU64, Ordering};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard};
use tokio::sync::mpsc;
use tokio::sync::mpsc::error::TrySendError;
use tokio::sync::watch;

/// Address of a session in the table: the other side, the number, and whether we named the session.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SessionKey {
    pub peer: PeerId,
    pub session: u64,
    pub numbered_by_us: bool,
}

/// Live sessions of the transport: where to hand streams that arrived with a `Stream` header.
#[derive(Default)]
pub struct Sessions {
    stream_queues: Mutex<HashMap<SessionKey, mpsc::Sender<StreamPair>>>,
    /// Only a handshake adds a node here.
    idle_aware: watch::Sender<HashSet<PeerId>>,
    /// Only a handshake adds a node here. The value is the number of its last handshake.
    sleepers: watch::Sender<HashMap<PeerId, u64>>,
    handshakes: AtomicU64,
    idle_peers: IdlePeers,
}

impl Sessions {
    pub fn new() -> Self {
        Self::default()
    }

    /// As `new`, and tells `limits` how long to wait for each idle node.
    pub fn with_limits(limits: Arc<dyn SilenceLimits>) -> Self {
        Self {
            idle_peers: IdlePeers::new(limits),
            ..Self::default()
        }
    }

    /// Records whether the session said that its node is idle.
    pub fn set_peer_idle(&self, key: SessionKey, idle: bool) {
        self.idle_peers.set(key, idle);
    }

    fn lock_stream_queues(&self) -> MutexGuard<'_, HashMap<SessionKey, mpsc::Sender<StreamPair>>> {
        self.stream_queues.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn insert(&self, key: SessionKey, tx: mpsc::Sender<StreamPair>) {
        self.lock_stream_queues().insert(key, tx);
    }

    /// Sets the mark of a node; the readers wake only if it changed.
    pub fn set_idle_aware(&self, peer: PeerId, aware: bool) {
        self.idle_aware.send_if_modified(|peers| match aware {
            true => peers.insert(peer),
            false => peers.remove(&peer),
        });
    }

    pub fn idle_aware(&self) -> watch::Receiver<HashSet<PeerId>> {
        self.idle_aware.subscribe()
    }

    /// Sets whether a node can fall asleep. The silence limit changes first, then the readers wake.
    /// Each `true` is a new handshake: the node is awake now.
    pub fn set_sleeper(&self, peer: PeerId, sleeper: bool) {
        self.sleepers.send_if_modified(|peers| {
            self.idle_peers.set_sleeper(peer, sleeper);
            match sleeper {
                true => {
                    let number = self.handshakes.fetch_add(1, Ordering::Relaxed);
                    peers.insert(peer, number);
                    true
                }
                false => peers.remove(&peer).is_some(),
            }
        });
    }

    pub fn sleepers(&self) -> watch::Receiver<HashMap<PeerId, u64>> {
        self.sleepers.subscribe()
    }

    /// Takes a slot in the session queue before `Ack` is written: the stream is handed over only once the reply has gone out.
    /// `Err` — the refusal code; a closed queue is forgotten.
    pub fn reserve(&self, key: SessionKey) -> Result<mpsc::OwnedPermit<StreamPair>, u32> {
        let tx = self
            .lock_stream_queues()
            .get(&key)
            .cloned()
            .ok_or(REFUSE_NO_SESSION)?;
        tx.try_reserve_owned().map_err(|e| {
            if matches!(e, TrySendError::Closed(_)) {
                self.remove(key);
            }
            REFUSE_SESSION_CLOSED
        })
    }

    pub fn remove(&self, key: SessionKey) {
        self.lock_stream_queues().remove(&key);
        self.idle_peers.set(key, false);
    }

    /// Forgets all sessions; their receivers see the end of the queue.
    pub fn close_all(&self) {
        self.lock_stream_queues().clear();
        self.sleepers.send_if_modified(|peers| {
            self.idle_peers.clear();
            !std::mem::take(peers).is_empty()
        });
    }
}

#[cfg(test)]
#[path = "table_tests.rs"]
mod tests;
