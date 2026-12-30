//! The dial of one pool connection: it runs in its own task, so a request that gives up does not stop it.
//! All requests to the member wait for the same dial.

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{anyhow, Result};
use tokio::sync::watch;
use tokio::time::timeout;

use crate::node::output::short_peer_id;
use crate::transport::net::{NetStack, PeerConn, PeerId, ServiceId};

use super::traffic::{Direction, ExitTraffic};

/// The result of a dial; an error is kept as text, because each waiting request gets its own copy.
type Dialed = std::result::Result<Arc<dyn PeerConn>, String>;

/// The connection cell of one member: a dial in progress or its result. Clones share it.
#[derive(Clone)]
pub(super) struct DialCell {
    done: watch::Receiver<Option<Dialed>>,
}

impl DialCell {
    /// Starts `dial` in its own task. The task ends early when the last clone of the cell is dropped, so
    /// `dial` must not hold the pool.
    pub(super) fn start(
        dial: impl Future<Output = Result<Arc<dyn PeerConn>>> + Send + 'static,
    ) -> DialCell {
        let (sender, done) = watch::channel(None);
        crate::node::output::spawn(run(dial, sender));
        DialCell { done }
    }

    /// A cell that already holds `conn`.
    #[cfg(test)]
    pub(super) fn ready(conn: Arc<dyn PeerConn>) -> DialCell {
        let (_, done) = watch::channel(Some(Ok(conn)));
        DialCell { done }
    }

    /// Waits for the dial to end. It has no limit of its own: the dial has one.
    pub(super) async fn conn(&self) -> Result<Arc<dyn PeerConn>> {
        let mut done = self.done.clone();
        let outcome = done.wait_for(Option::is_some).await;
        match outcome.ok().and_then(|outcome| outcome.clone()) {
            Some(dialed) => dialed.map_err(|text| anyhow!(text)),
            None => Err(anyhow!("connection didn't open: the dial stopped")),
        }
    }

    /// The dial still runs, or its connection is open.
    pub(super) fn is_usable(&self) -> bool {
        match &*self.done.borrow() {
            Some(Ok(conn)) => !conn.is_closed(),
            Some(Err(_)) => false,
            // An error here means that the task ended without a result.
            None => self.done.has_changed().is_ok(),
        }
    }

    /// `stable_id` of the connection, if the dial gave one.
    pub(super) fn id(&self) -> Option<u64> {
        match &*self.done.borrow() {
            Some(Ok(conn)) => Some(conn.stable_id()),
            _ => None,
        }
    }
}

async fn run(
    dial: impl Future<Output = Result<Arc<dyn PeerConn>>>,
    sender: watch::Sender<Option<Dialed>>,
) {
    tokio::select! {
        out = dial => {
            sender.send_replace(Some(out.map_err(|e| e.to_string())));
        }
        () = sender.closed() => {}
    }
}

/// What one dial needs. It is a copy of the pool settings, not the pool.
pub(super) struct Dial {
    pub stack: NetStack,
    pub peer: PeerId,
    pub svc: ServiceId,
    pub traffic: Option<ExitTraffic>,
    /// Limit of the dial, counted from its start.
    pub wait: Duration,
}

impl Dial {
    /// Opens a connection to the member and starts its watchers.
    pub(super) async fn connect(self) -> Result<Arc<dyn PeerConn>> {
        let id = short_peer_id(&self.peer);
        let dialed = timeout(self.wait, self.stack.connect(self.peer, self.svc)).await;
        let conn = match dialed {
            Ok(conn) => conn.map_err(|e| anyhow!("connection to {id} didn't open: {e}"))?,
            Err(_) => {
                let secs = self.wait.as_secs();
                return Err(anyhow!(
                    "connection to {id} didn't open: still not connected after {secs} s"
                ));
            }
        };
        super::pool::spawn_link_stats_log(conn.clone(), self.peer, self.svc);
        if let Some(traffic) = &self.traffic {
            traffic.watch(conn.clone(), Direction::ThroughPeer);
        }
        Ok(conn)
    }
}

#[cfg(test)]
#[path = "pool_dial_tests.rs"]
mod tests;
