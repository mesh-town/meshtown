//! The idle mode of this node in the library: while the node is idle, the library sends its maintenance packets only on
//! the common beat, together with the keepalives of the links.

use crate::transport::net::idle::{changed, IdleSwitch};
use std::future::pending;
use std::sync::Arc;
use tokio::sync::watch;
use townjump_dht_peeroxide::{PeeroxideDht, PeeroxideRelay};

/// A node of the library, which sends the maintenance packets.
pub(crate) trait Maintenance: Send + Sync {
    /// Whether the packets go out on `beat` and not on their own timers.
    fn set_on_beat(&self, on: bool);
    fn beat(&self);
}

impl Maintenance for PeeroxideDht {
    fn set_on_beat(&self, on: bool) {
        PeeroxideDht::set_on_beat(self, on);
    }

    fn beat(&self) {
        PeeroxideDht::beat(self);
    }
}

impl Maintenance for PeeroxideRelay {
    fn set_on_beat(&self, on: bool) {
        PeeroxideRelay::set_on_beat(self, on);
    }

    fn beat(&self) {
        PeeroxideRelay::beat(self);
    }
}

/// Passes the idle mode of this node on to one node of the library at a time.
pub(crate) struct IdleFollower {
    on: watch::Receiver<bool>,
    beat: watch::Receiver<u64>,
}

impl IdleFollower {
    pub(crate) fn new(idle: &IdleSwitch) -> Self {
        Self {
            on: idle.watch(),
            beat: idle.beat(),
        }
    }

    /// Tells a node that has just started the mode of now. The beats so far were not for it.
    pub(crate) fn start(&mut self, node: &(impl Maintenance + ?Sized)) {
        self.beat.mark_unchanged();
        node.set_on_beat(*self.on.borrow_and_update());
    }

    /// Passes on each change and never ends; waits for ever without a node. The mode goes first: a beat outside the
    /// idle mode does nothing. Cancel safe: the next call passes on what came between the two.
    pub(crate) async fn follow(&mut self, node: Option<&(impl Maintenance + ?Sized)>) {
        let Some(node) = node else {
            return pending().await;
        };
        loop {
            tokio::select! {
                biased;
                _ = changed(&mut self.on) => node.set_on_beat(*self.on.borrow_and_update()),
                _ = changed(&mut self.beat) => node.beat(),
            }
        }
    }
}

/// Follows `idle` until the transport closes.
pub(super) async fn follow_idle(
    idle: &IdleSwitch,
    node: Arc<dyn Maintenance>,
    mut closed: watch::Receiver<bool>,
) {
    let mut idle = IdleFollower::new(idle);
    idle.start(&*node);
    tokio::select! {
        biased;
        _ = closed.wait_for(|c| *c) => {}
        () = idle.follow(Some(&*node)) => {}
    }
}

#[cfg(test)]
#[path = "beat_tests.rs"]
mod tests;
