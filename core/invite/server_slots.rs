//! The places of the invite server: how many requests it answers at once.
//!
//! What it does: a request takes a place after its proof or signature is checked and gives it back when the
//! answer is ready; one node holds at most one place for newcomer requests.
//! What it doesn't do: no limit on connections that have not sent a valid request.
//! Links: taken in `server_owner` (newcomer requests) and `server` (HOLD).

use std::collections::HashSet;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use super::server::MAX_REDEEMS;
use crate::transport::net::PeerId;

type Nodes = Arc<Mutex<HashSet<PeerId>>>;

#[derive(Clone)]
pub(super) struct Slots {
    pub(super) free: Arc<Semaphore>,
    nodes: Nodes,
}

/// A taken place; dropping it gives the place back, also when the task is cancelled.
pub(super) struct Slot {
    _permit: OwnedSemaphorePermit,
    _mark: Option<NodeMark>,
}

/// The note that this node holds a place for a newcomer request.
struct NodeMark {
    nodes: Nodes,
    node: PeerId,
}

impl Drop for NodeMark {
    fn drop(&mut self) {
        lock(&self.nodes).remove(&self.node);
    }
}

fn lock(nodes: &Nodes) -> MutexGuard<'_, HashSet<PeerId>> {
    nodes.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Slots {
    pub(super) fn new() -> Self {
        Slots {
            free: Arc::new(Semaphore::new(MAX_REDEEMS)),
            nodes: Nodes::default(),
        }
    }

    /// A place for a HOLD; `None` — all places are taken.
    pub(super) fn for_hold(&self) -> Option<Slot> {
        let permit = self.free.clone().try_acquire_owned().ok()?;
        Some(Slot {
            _permit: permit,
            _mark: None,
        })
    }

    /// A place for a newcomer request of `node`; `None` — all places are taken, or the node holds one.
    pub(super) fn for_newcomer(&self, node: PeerId) -> Option<Slot> {
        let mut slot = self.for_hold()?;
        if !lock(&self.nodes).insert(node) {
            return None;
        }
        slot._mark = Some(NodeMark {
            nodes: self.nodes.clone(),
            node,
        });
        Some(slot)
    }
}
