//! Node address: an id plus hints on how to reach it, and a link to the relay.
//! There is no parsing or printing of addresses here.

use crate::transport::net::id::PeerId;
use std::net::{SocketAddr, SocketAddrV4};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum RelayRef {
    Url(String),
    Peer(PeerId),
    /// A relay of unknown owner: the receiving side knows only that the session is relayed.
    Unnamed,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum AddrHint {
    Ip(SocketAddr),
    Relay(RelayRef),
    Opaque { kind: u64, bytes: Vec<u8> },
}

impl AddrHint {
    /// The direct address of an `Ip` hint.
    pub fn ip(&self) -> Option<SocketAddr> {
        match self {
            AddrHint::Ip(a) => Some(*a),
            _ => None,
        }
    }

    /// The direct IPv4 address of an `Ip` hint.
    pub fn v4(&self) -> Option<SocketAddrV4> {
        match self.ip()? {
            SocketAddr::V4(a) => Some(a),
            SocketAddr::V6(_) => None,
        }
    }

    /// The URL of a `Relay(Url)` hint; `Relay(Peer)`, `Unnamed` and `Opaque` have none.
    pub fn relay_url(&self) -> Option<&str> {
        match self {
            AddrHint::Relay(RelayRef::Url(u)) => Some(u),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PeerAddr {
    pub id: PeerId,
    pub hints: Vec<AddrHint>,
}

impl PeerAddr {
    pub fn new(id: PeerId) -> Self {
        PeerAddr {
            id,
            hints: Vec::new(),
        }
    }

    /// Merges hints without repeats, own ones first; an unknown `id` does nothing.
    pub fn merge(&mut self, other: &PeerAddr) {
        if other.id != self.id {
            return;
        }
        for hint in &other.hints {
            if !self.hints.contains(hint) {
                self.hints.push(hint.clone());
            }
        }
    }
}

#[cfg(test)]
#[path = "addr_tests.rs"]
mod tests;
