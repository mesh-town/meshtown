//! The limits on the entries that other nodes send: bytes per author, and a small reserve for unknown authors.
//! The own entries of this node and the entries read from the file have no limits.

use super::entry::WireEntry;
use crate::transport::net::id::PeerId;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// What one entry costs besides its key and value.
pub(crate) const ENTRY_OVERHEAD: usize = 256;
/// The bytes of one author. The 32 parts of the decisions of each former admin fit.
pub(crate) const MAX_AUTHOR_BYTES: usize = 8 * 1024 * 1024;
/// The reserve for all unknown authors together: how many, and their bytes.
pub(crate) const MAX_STRANGERS: usize = 256;
pub(crate) const MAX_STRANGER_BYTES: usize = 1024 * 1024;

/// The authors that are not strangers. `None`: the node does not know them, so there is no reserve.
pub(crate) type Known = Option<Arc<BTreeSet<PeerId>>>;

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

/// The limits for one batch of entries: the known authors and how full the reserve is.
pub(crate) struct Intake {
    me: PeerId,
    known: Option<BTreeSet<[u8; 32]>>,
    strangers: usize,
    stranger_bytes: usize,
}

impl Intake {
    pub(crate) fn new(known: Known, me: PeerId, costs: &Costs) -> Intake {
        let known = known.map(|k| k.iter().map(|p| *p.as_bytes()).collect::<BTreeSet<_>>());
        let mut intake = Intake {
            me,
            known,
            strangers: 0,
            stranger_bytes: 0,
        };
        for (author, bytes) in &costs.0 {
            if intake.is_stranger(author) {
                intake.strangers += 1;
                intake.stranger_bytes += bytes;
            }
        }
        intake
    }

    fn is_stranger(&self, author: &[u8; 32]) -> bool {
        author != self.me.as_bytes() && self.known.as_ref().is_some_and(|k| !k.contains(author))
    }

    /// Whether `w` may enter in place of an entry that costs `old`. A yes is counted in the reserve.
    /// An entry that does not make its author cost more always may.
    pub(crate) fn admit(&mut self, costs: &Costs, w: &WireEntry, old: Option<usize>) -> bool {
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
        self.reserve(costs.of(&w.author) == 0, old_bytes, new, grows)
    }

    fn reserve(&mut self, first: bool, old: usize, new: usize, grows: bool) -> bool {
        let strangers = self.strangers + usize::from(first);
        let bytes = self.stranger_bytes - old + new;
        if grows && (strangers > MAX_STRANGERS || bytes > MAX_STRANGER_BYTES) {
            return false;
        }
        (self.strangers, self.stranger_bytes) = (strangers, bytes);
        true
    }
}

#[cfg(test)]
#[path = "quota_tests.rs"]
mod tests;
