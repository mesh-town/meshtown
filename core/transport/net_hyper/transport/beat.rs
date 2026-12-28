//! The idle mode of this node in the library: while the node is idle, the library sends its maintenance packets only on
//! the common beat, together with the keepalives of the links.

use crate::transport::net::idle::{changed, IdleSwitch};
use std::sync::Arc;
use tokio::sync::watch;
use townjump_dht_peeroxide::PeeroxideDht;

/// The part of the library that sends the maintenance packets.
pub(super) trait Maintenance: Send + Sync {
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

/// Follows `idle` until the transport closes. The mode goes first: a beat outside the idle mode does nothing.
pub(super) async fn follow_idle(
    idle: &IdleSwitch,
    node: Arc<dyn Maintenance>,
    mut closed: watch::Receiver<bool>,
) {
    let (mut on, mut beat) = (idle.watch(), idle.beat());
    node.set_on_beat(*on.borrow_and_update());
    loop {
        tokio::select! {
            biased;
            _ = closed.wait_for(|c| *c) => return,
            _ = changed(&mut on) => node.set_on_beat(*on.borrow_and_update()),
            _ = changed(&mut beat) => node.beat(),
        }
    }
}

#[cfg(test)]
#[path = "beat_tests.rs"]
mod tests;
