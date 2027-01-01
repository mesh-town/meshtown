//! The replica's in-memory state: the map "(author, key) → entry", merging, the author's clock, summaries for reconciliation.

use super::entry::{check, to_entry, wins, WireEntry};
use super::quota::{cost, Costs, Intake, Known, Merged};
use crate::transport::net::id::PeerId;
use crate::transport::net::replica::{ReplicaEntry, ReplicaId};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A per-author summary for reconciliation: where it differs between two nodes, those author entries are what is missing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct WriterSum {
    pub author: [u8; 32],
    pub max_ts_micros: u64,
    pub count: u32,
    pub digest: [u8; 32],
}

pub(crate) struct ReplicaState {
    id: ReplicaId,
    me: PeerId,
    entry_by_author_key: BTreeMap<([u8; 32], Vec<u8>), WireEntry>,
    /// What the entries of each author cost, for the limits of `quota`.
    cost_by_author: Costs,
    /// Grows with every merge that changed the map: it shows that a session managed to merge something.
    generation: u64,
}

impl ReplicaState {
    pub(crate) fn new(id: ReplicaId, me: PeerId) -> ReplicaState {
        ReplicaState {
            id,
            me,
            entry_by_author_key: BTreeMap::new(),
            cost_by_author: Costs::default(),
            generation: 0,
        }
    }

    pub(crate) fn id(&self) -> ReplicaId {
        self.id
    }

    pub(crate) fn generation(&self) -> u64 {
        self.generation
    }

    /// Builds the state from the file's entries; the second number is how many were dropped by the check.
    pub(crate) fn from_entries(
        id: ReplicaId,
        me: PeerId,
        all: Vec<WireEntry>,
    ) -> (ReplicaState, u32) {
        let mut state = ReplicaState::new(id, me);
        let mut rejected = 0u32;
        for w in all {
            let ok = check(&state.id, &w).is_ok();
            rejected += u32::from(!ok);
            if ok {
                state.merge(w);
            }
        }
        (state, rejected)
    }

    /// Merges an already verified entry; `true` if the map changed.
    pub(crate) fn merge(&mut self, w: WireEntry) -> bool {
        let slot = (w.author, w.key.clone());
        let old = self.entry_by_author_key.get(&slot);
        if old.is_some_and(|old| !wins(&w, old)) {
            return false;
        }
        let old_cost = old.map_or(0, cost);
        self.cost_by_author.replace(w.author, old_cost, cost(&w));
        self.entry_by_author_key.insert(slot, w);
        self.generation += 1;
        true
    }

    /// The limits for the entries of one session or broadcast from other nodes.
    pub(crate) fn intake(&self, known: Known) -> Intake {
        Intake::new(known, self.me)
    }

    /// `merge` for a verified entry from another node: over a limit it is refused.
    pub(crate) fn merge_limited(&mut self, w: WireEntry, intake: &mut Intake) -> Merged {
        let old = self.entry_by_author_key.get(&(w.author, w.key.clone()));
        if old.is_some_and(|old| !wins(&w, old)) {
            return Merged::Kept;
        }
        if !intake.admit(&self.cost_by_author, self.generation, &w, old.map(cost)) {
            return Merged::Refused;
        }
        let current = intake.is_current(self.generation);
        self.merge(w);
        if current {
            intake.mark(self.generation);
        }
        Merged::Changed
    }

    #[cfg(test)]
    pub(crate) fn cost_of(&self, author: PeerId) -> usize {
        self.cost_by_author.of(author.as_bytes())
    }

    /// The `ts_micros` of a new own entry: the clock, but strictly later than the own previous entry
    /// of this key (tombstones too) and not earlier than `not_before`.
    pub(crate) fn next_ts_micros(&self, key: &[u8], now_micros: u64, not_before: u64) -> u64 {
        let prev = self
            .entry_by_author_key
            .get(&(*self.me.as_bytes(), key.to_vec()));
        let after_prev = prev.map_or(0, |w| w.ts_micros.saturating_add(1));
        now_micros.max(after_prev).max(not_before)
    }

    /// A live entry of an author by exact key; a tombstone is `None`, as in `MemSync`.
    pub(crate) fn get(&self, author: PeerId, key: &[u8]) -> Option<ReplicaEntry> {
        let w = self
            .entry_by_author_key
            .get(&(*author.as_bytes(), key.to_vec()))?;
        let entry = to_entry(author, w);
        (!entry.is_tombstone()).then_some(entry)
    }

    /// All entries with a key prefix (tombstones too), in "author, key" order.
    pub(crate) fn scan(&self, prefix: &[u8]) -> Vec<ReplicaEntry> {
        let with_prefix = self
            .entry_by_author_key
            .values()
            .filter(|w| w.key.starts_with(prefix));
        with_prefix.filter_map(|w| self.entry_of(w)).collect()
    }

    /// For each key the entry with the greatest `(ts_micros, author)`; tombstones included.
    pub(crate) fn latest_per_key(&self, prefix: &[u8]) -> Vec<ReplicaEntry> {
        let mut best: BTreeMap<Vec<u8>, ReplicaEntry> = BTreeMap::new();
        for e in self.scan(prefix) {
            let rank = |x: &ReplicaEntry| (x.ts_micros, *x.author.as_bytes());
            let beats = best.get(&e.key).is_none_or(|old| rank(&e) > rank(old));
            if beats {
                best.insert(e.key.clone(), e);
            }
        }
        best.into_values().collect()
    }

    fn entry_of(&self, w: &WireEntry) -> Option<ReplicaEntry> {
        let author = PeerId::from_bytes(&w.author).ok()?;
        Some(to_entry(author, w))
    }

    /// A summary per author, ordered by author.
    pub(crate) fn summary(&self) -> Vec<WriterSum> {
        let mut sums: Vec<(WriterSum, blake3::Hasher)> = Vec::new();
        for w in self.entry_by_author_key.values() {
            let fresh = sums.last().is_none_or(|(s, _)| s.author != w.author);
            if fresh {
                sums.push((blank_sum(w.author), blake3::Hasher::new()));
            }
            let (sum, hasher) = sums.last_mut().expect("just added");
            sum.max_ts_micros = sum.max_ts_micros.max(w.ts_micros);
            sum.count += 1;
            feed(hasher, w);
        }
        sums.into_iter()
            .map(|(mut sum, hasher)| {
                sum.digest = *hasher.finalize().as_bytes();
                sum
            })
            .collect()
    }

    /// All entries of authors whose summary at the counterpart differs or is absent. The own entries come
    /// first, then the authors with fewer entries: neither strangers nor one large author hold back the others.
    pub(crate) fn missing_for(&self, theirs: &[WriterSum]) -> Vec<WireEntry> {
        let differ = self.differing_authors(theirs);
        let mut missing: Vec<WireEntry> = self
            .entry_by_author_key
            .values()
            .filter(|w| differ.contains_key(&w.author))
            .cloned()
            .collect();
        let me = self.me.as_bytes();
        missing.sort_by_key(|w| (w.author != *me, differ[&w.author], w.author));
        missing
    }

    /// The own authors whose summary is not the same at the counterpart, with their entry counts.
    fn differing_authors(&self, theirs: &[WriterSum]) -> BTreeMap<[u8; 32], u32> {
        let theirs: BTreeMap<[u8; 32], &WriterSum> =
            theirs.iter().rev().map(|s| (s.author, s)).collect();
        let ours = self.summary().into_iter();
        ours.filter(|mine| theirs.get(&mine.author).copied() != Some(mine))
            .map(|mine| (mine.author, mine.count))
            .collect()
    }

    pub(crate) fn entries(&self) -> Vec<WireEntry> {
        self.entry_by_author_key.values().cloned().collect()
    }
}

fn blank_sum(author: [u8; 32]) -> WriterSum {
    WriterSum {
        author,
        max_ts_micros: 0,
        count: 0,
        digest: [0; 32],
    }
}

/// The author's hash takes `(len(key), key, ts_micros, blake3(value))`: so a value mismatch at an equal `ts_micros` is visible too.
fn feed(hasher: &mut blake3::Hasher, w: &WireEntry) {
    hasher.update(&(w.key.len() as u32).to_be_bytes());
    hasher.update(&w.key);
    hasher.update(&w.ts_micros.to_be_bytes());
    hasher.update(blake3::hash(&w.value).as_bytes());
}

#[cfg(test)]
#[path = "state_tests.rs"]
mod tests;
