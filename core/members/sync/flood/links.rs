//! The topic's link table: one link per peer, the choice on simultaneous dials, the time of the last frame.
//! There is no reading of frames, messages or dials here.

use super::held::Held;
use super::wire::{Frame, CLOSE_SHUTDOWN, CLOSE_SLOW};
use crate::transport::net::id::PeerId;
use crate::transport::net::idle::LinkMode;
use crate::transport::net::transport::PeerConn;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{mpsc, oneshot};
use tokio::time::Instant;

/// Whether to keep the new link instead of the current one. The new one wins if it was dialed by the same side as the current
/// (which it has already lost) or the dialers differ and the new one was dialed by the smaller `PeerId`.
pub fn keeps_new(me: PeerId, peer: PeerId, current_dialer: PeerId, new_dialer: PeerId) -> bool {
    new_dialer == current_dialer || new_dialer == me.min(peer)
}

pub struct Link {
    pub link_no: u64,
    pub dialer: PeerId,
    pub conn: Arc<dyn PeerConn>,
    pub out: mpsc::Sender<Frame>,
    /// When the last frame came; at first, when the link was made.
    pub heard: Instant,
    pub held: Held,
}

impl Link {
    /// The other node is idle: each packet to it can wake its radio.
    fn sleeps(&self) -> bool {
        *self.conn.idle_watch().mode.borrow() == LinkMode::IdleThere
    }

    /// Queues or holds the frame. `false`: the queue is full.
    fn offer(&mut self, frame: Frame) -> bool {
        if Held::can_wait(&frame) && self.sleeps() {
            self.held.hold(frame);
            return true;
        }
        self.out.try_send(frame).is_ok()
    }

    fn close_slow(&self) {
        self.conn.close(CLOSE_SLOW, b"slow");
    }
}

/// The result of `place`.
pub enum Placed {
    /// The first link with the peer.
    Up,
    /// The new one took the place of the old one (hand the old one over to be closed).
    Replaced(Link),
    /// The new one lost (hand it over to be closed).
    Rejected(Link),
}

pub struct Links {
    me: PeerId,
    /// A current link that is silent for this long loses to each new link. A live link can be silent for up to
    /// 20 s (the beat of an idle node), so the limit (30 s) is longer.
    stale_after: Duration,
    by_peer: HashMap<PeerId, Link>,
}

impl Links {
    pub fn new(me: PeerId, stale_after: Duration) -> Links {
        Links {
            me,
            stale_after,
            by_peer: HashMap::new(),
        }
    }

    pub fn place(&mut self, peer: PeerId, link: Link) -> Placed {
        let Some(cur) = self.by_peer.get(&peer) else {
            self.by_peer.insert(peer, link);
            return Placed::Up;
        };
        // A link can live in silence for long, and the other node can be gone from it: then it dials again.
        let stale = cur.heard.elapsed() >= self.stale_after;
        if stale || keeps_new(self.me, peer, cur.dialer, link.dialer) {
            let old = self.by_peer.insert(peer, link);
            return old.map_or(Placed::Up, Placed::Replaced);
        }
        Placed::Rejected(link)
    }

    /// Removes the link only if it is still the current one (the number matches); closes the removed one.
    pub fn remove_if(&mut self, peer: PeerId, link_no: u64) -> bool {
        let current = self.is_current(peer, link_no);
        let removed = current.then(|| self.by_peer.remove(&peer)).flatten();
        removed
            .iter()
            .for_each(|l| l.conn.close(CLOSE_SHUTDOWN, b"gone"));
        current
    }

    /// A frame came on the link `link_no`; `false` if it is not the current one. What the link held goes out.
    pub fn heard(&mut self, peer: PeerId, link_no: u64) -> bool {
        let link = self.by_peer.get_mut(&peer);
        let Some(link) = link.filter(|l| l.link_no == link_no) else {
            return false;
        };
        link.heard = Instant::now();
        if !link.held.release(&link.out) {
            link.close_slow();
        }
        true
    }

    /// The link `link_no` is the current one for this peer.
    pub fn is_current(&self, peer: PeerId, link_no: u64) -> bool {
        self.by_peer
            .get(&peer)
            .is_some_and(|l| l.link_no == link_no)
    }

    /// Tests only: the number of links.
    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.by_peer.len()
    }

    pub fn contains(&self, peer: PeerId) -> bool {
        self.by_peer.contains_key(&peer)
    }

    /// Sends the frame to all peers except `except`; a full queue means the peer is too slow.
    pub fn send(&mut self, except: Option<PeerId>, frame: &Frame) {
        let others = self.by_peer.iter_mut().filter(|(p, _)| Some(**p) != except);
        for (_, link) in others {
            if !link.offer(frame.clone()) {
                link.close_slow();
            }
        }
    }

    /// Ends `done` when packets to `peer` do not wake its radio: now, or after the next frame of an idle node.
    pub fn radio_on(&mut self, peer: PeerId, done: oneshot::Sender<()>) {
        let link = self.by_peer.get_mut(&peer);
        if let Some(link) = link.filter(|l| l.sleeps()) {
            link.held.wait(done);
        }
    }
}

impl Drop for Links {
    fn drop(&mut self) {
        let all = self.by_peer.values();
        all.for_each(|l| l.conn.close(CLOSE_SHUTDOWN, b"shutdown"));
    }
}

#[cfg(test)]
#[path = "links_tests.rs"]
mod tests;
