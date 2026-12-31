//! The limits on the entries that other nodes send: bytes per author, and a small reserve for unknown authors.
//! The own entries of this node and the entries read from the file have no limits.

use super::entry::WireEntry;
use crate::transport::net::id::PeerId;
use crate::transport::net::sync_backend::Authors;
use std::collections::BTreeMap;
use std::sync::Arc;

/// What one entry costs besides its key and value.
pub(crate) const ENTRY_OVERHEAD: usize = 256;
/// The bytes of one author. The 32 parts of the decisions of each former admin fit.
pub(crate) const MAX_AUTHOR_BYTES: usize = 8 * 1024 * 1024;
/// The reserve for all unknown authors together: how many, and their bytes.
pub(crate) const MAX_STRANGERS: usize = 256;
pub(crate) const MAX_STRANGER_BYTES: usize = 1024 * 1024;
/// The reserve of a node that still learns the list: most of the town is unknown to it.
pub(crate) const NEW_NODE_STRANGERS: usize = 10_000;
pub(crate) const NEW_NODE_STRANGER_BYTES: usize = 64 * 1024 * 1024;

/// The authors that are not strangers. `None`: no source of authors, so there is no reserve.
pub(crate) type Known = Option<Arc<Authors>>;

/// What happened to a verified entry from another node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Merged {
    Changed,
    /// The replica already has this entry or a newer one.
    Kept,
    Refused,
}

pub(crate) fn cost(w: &WireEntry) -> usize {
    w.key.len() + w.value.len() + ENTRY_OVERHEAD
}

/// The cost of the stored entries of each author.
#[derive(Default)]
pub(crate) struct Costs(BTreeMap<[u8; 32], usize>);

impl Costs {
    pub(crate) fn replace(&mut self, author: [u8; 32], old: usize, new: usize) {
        let total = self.0.entry(author).or_default();
        *total = *total - old + new;
    }

    pub(crate) fn of(&self, author: &[u8; 32]) -> usize {
        self.0.get(author).copied().unwrap_or(0)
    }
}

/// The limits for one session or broadcast: the known authors and how full the reserve is.
pub(crate) struct Intake {
    me: PeerId,
    known: Known,
    strangers: usize,
    stranger_bytes: usize,
    /// The state generation that the two counts describe; `None` — not counted yet.
    seen: Option<u64>,
}

impl Intake {
    pub(crate) fn new(known: Known, me: PeerId) -> Intake {
        Intake {
            me,
            known,
            strangers: 0,
            stranger_bytes: 0,
            seen: None,
        }
    }

    /// Whether the counts describe the state at `generation`.
    pub(crate) fn is_current(&self, generation: u64) -> bool {
        self.seen == Some(generation)
    }

    pub(crate) fn mark(&mut self, generation: u64) {
        self.seen = Some(generation);
    }

    fn is_stranger(&self, author: &[u8; 32]) -> bool {
        author != self.me.as_bytes() && self.known.as_ref().is_some_and(|k| !k.ids.contains(author))
    }

    /// Counts the reserve again if another writer changed the state.
    fn refresh(&mut self, costs: &Costs, generation: u64) {
        if self.is_current(generation) {
            return;
        }
        let strangers = costs.0.iter().filter(|(a, _)| self.is_stranger(a));
        let (count, bytes) = strangers.fold((0, 0), |(n, sum), (_, b)| (n + 1, sum + b));
        (self.strangers, self.stranger_bytes) = (count, bytes);
        self.mark(generation);
    }

    fn limits(&self) -> (usize, usize) {
        match self.known.as_ref().is_some_and(|k| k.learning) {
            true => (NEW_NODE_STRANGERS, NEW_NODE_STRANGER_BYTES),
            false => (MAX_STRANGERS, MAX_STRANGER_BYTES),
        }
    }

    /// Whether `w` may enter in place of an entry that costs `old`. A yes is counted in the reserve.
    /// An entry that does not make its author cost more always may.
    pub(crate) fn admit(
        &mut self,
        costs: &Costs,
        generation: u64,
        w: &WireEntry,
        old: Option<usize>,
    ) -> bool {
        let (new, old_bytes) = (cost(w), old.unwrap_or(0));
        let grows = old.is_none_or(|old| new > old);
        if w.author == *self.me.as_bytes() {
            return true;
        }
        let total = costs.of(&w.author) - old_bytes + new;
        if grows && total > MAX_AUTHOR_BYTES {
            return false;
        }
        if !self.is_stranger(&w.author) {
            return true;
        }
        self.refresh(costs, generation);
        self.reserve(costs.of(&w.author) == 0, old_bytes, new, grows)
    }

    fn reserve(&mut self, first: bool, old: usize, new: usize, grows: bool) -> bool {
        let strangers = self.strangers + usize::from(first);
        let bytes = self.stranger_bytes - old + new;
        let (max_strangers, max_bytes) = self.limits();
        if grows && (strangers > max_strangers || bytes > max_bytes) {
            return false;
        }
        (self.strangers, self.stranger_bytes) = (strangers, bytes);
        true
    }
}

#[cfg(test)]
#[path = "quota_tests.rs"]
mod tests;
