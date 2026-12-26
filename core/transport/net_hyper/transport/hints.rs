//! Direct-dial addresses of peers: hints given by invites and the cache, and the addresses that worked.
//! The worked addresses are a list of their own: a hint list can carry old addresses and must not push them out.

use crate::transport::net::addr::{AddrHint, PeerAddr};
use crate::transport::net::id::PeerId;
use crate::transport::net_hyper::book_cap::make_room;
use crate::transport::recent_addrs::recent_pair;
use std::collections::HashMap;
use std::net::SocketAddrV4;
use std::sync::{Mutex, MutexGuard};

/// How many hints are kept per peer, the newest first.
pub(super) const MAX_HINTS_PER_PEER: usize = 2;
/// How many addresses one dial tries directly: two that worked and one more, so that a new hint is tried too.
pub(super) const MAX_DIRECT_TRIES: usize = 3;

#[derive(Default)]
struct Entry {
    hints: Vec<SocketAddrV4>,
    proven: Option<SocketAddrV4>,
    /// The pair of `recent_pair`, the newest first. The earlier one can come from the hints.
    worked: Vec<SocketAddrV4>,
    touched: u64,
}

#[derive(Default)]
struct Book {
    peers: HashMap<PeerId, Entry>,
    clock: u64,
}

impl Book {
    fn entry(&mut self, peer: PeerId) -> &mut Entry {
        self.clock += 1;
        let clock = self.clock;
        make_room(&mut self.peers, peer, |e| e.touched);
        let entry = self.peers.entry(peer).or_default();
        entry.touched = clock;
        entry
    }
}

/// Hints, worked and proven addresses per peer. Only IPv4 `Ip` hints are kept: that is what a direct dial takes.
#[derive(Default)]
pub(super) struct HintBook {
    book: Mutex<Book>,
}

impl HintBook {
    fn lock(&self) -> MutexGuard<'_, Book> {
        self.book.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Remembers the IPv4 hints of `addr`; a duplicate moves to the front.
    pub(super) fn note(&self, addr: &PeerAddr) {
        let found: Vec<SocketAddrV4> = addr.hints.iter().filter_map(AddrHint::v4).collect();
        if found.is_empty() {
            return;
        }
        let mut book = self.lock();
        let entry = book.entry(addr.id);
        for at in found {
            entry.hints.retain(|known| *known != at);
            entry.hints.insert(0, at);
        }
        entry.hints.truncate(MAX_HINTS_PER_PEER);
    }

    /// A session with `peer` was set up at `at`. The earlier address is chosen from the worked ones and the hints:
    /// before the first session, a cached home address is only a hint.
    pub(super) fn worked(&self, peer: PeerId, at: SocketAddrV4) {
        let mut book = self.lock();
        let entry = book.entry(peer);
        let known = [&entry.worked[..], &entry.hints[..]].concat();
        entry.worked = recent_pair(at, &known);
    }

    /// Addresses to dial directly: the worked ones first, then the hints, no repeats.
    pub(super) fn targets(&self, peer: PeerId) -> Vec<SocketAddrV4> {
        let book = self.lock();
        let Some(entry) = book.peers.get(&peer) else {
            return Vec::new();
        };
        let mut out = entry.worked.clone();
        for at in &entry.hints {
            if !out.contains(at) {
                out.push(*at);
            }
        }
        out.truncate(MAX_DIRECT_TRIES);
        out
    }

    /// `at` answered a direct dial with the right key.
    pub(super) fn prove(&self, peer: PeerId, at: SocketAddrV4) {
        self.lock().entry(peer).proven = Some(at);
        self.worked(peer, at);
    }

    /// A direct dial of `at` failed: it stops being proven. It stays where it is: a home address does not answer
    /// outside the home, but the node needs it again.
    pub(super) fn disprove(&self, peer: PeerId, at: SocketAddrV4) {
        let mut book = self.lock();
        let Some(entry) = book.peers.get_mut(&peer) else {
            return;
        };
        if entry.proven == Some(at) {
            entry.proven = None;
        }
    }

    pub(super) fn proven(&self, peer: PeerId) -> Option<SocketAddrV4> {
        self.lock().peers.get(&peer).and_then(|e| e.proven)
    }
}

#[cfg(test)]
#[path = "hints_tests.rs"]
mod tests;
