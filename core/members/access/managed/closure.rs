//! The tally of an administered network: the pass over the timeline repeated until the set of pinned
//! exclusions stops growing, and the ledger built from the result.
//!
//! What it does: an exclusion of an admin voids that admin's earlier records, which can
//! void other exclusions. Every exclusion that took effect is pinned for the next pass and stays even if
//! its author is voided later, so the set only grows and the loop ends.
//! What it doesn't do: no I/O; the input is already parsed.

use std::collections::{BTreeMap, BTreeSet};

use crate::transport::net::PeerId;

use super::super::reason_text::reason_text;
use super::super::tally::{Admission, Exclusion, How, Ledger, TallyInput};
use super::events::{events, Act, Event, EventKey};
use super::roles::Replay;

/// Computes the ledger of the node `input.me` in a network created by `input.root`.
pub fn tally(input: &TallyInput) -> Ledger {
    let root = input.root;
    let all = events(input);
    let replay = settled(&all, root);
    ledger(root, input.me, &replay, &all, &input.notes)
}

/// Repeats the pass until the pinned exclusions stop growing.
fn settled(events: &[Event], root: PeerId) -> Replay {
    let limit = events.iter().filter(|e| e.act == Act::Exclude).count() + 1;
    let mut pinned: BTreeSet<EventKey> = BTreeSet::new();
    let mut rounds = 0;
    loop {
        let replay = Replay::run(events, root, &pinned);
        if replay.counted.is_subset(&pinned) {
            return replay;
        }
        pinned.extend(replay.counted.iter().copied());
        rounds += 1;
        debug_assert!(
            rounds <= limit,
            "the pinned exclusions stopped growing late"
        );
    }
}

/// Who `me` lets into its own view while it is not a member itself: the nodes it admitted.
fn own_admits(me: PeerId, replay: &Replay, all: &[Event]) -> BTreeSet<PeerId> {
    let outside = !replay.admitted.contains(&me);
    let own = all.iter().filter(|e| e.act == Act::Admit && e.author == me);
    own.filter(|_| outside).map(|e| e.subject).collect()
}

/// Admission records of admins that did not make their subject a member.
fn requests(root: PeerId, replay: &Replay, all: &[Event]) -> BTreeMap<PeerId, Admission> {
    let open = |e: &&Event| {
        let s = e.subject;
        let known = replay.members.contains(&s) || replay.excluded.contains_key(&s);
        e.act == Act::Admit && replay.admins.contains(&e.author) && s != root && !known
    };
    let ask = || Admission { label: None };
    all.iter()
        .filter(open)
        .map(|e| (e.subject, ask()))
        .collect()
}

/// The exclusions with the cleaned note of the record that excluded the node; a node that left has none.
fn with_reasons(
    excluded: &BTreeMap<PeerId, Exclusion>,
    notes: &BTreeMap<(PeerId, PeerId), String>,
) -> BTreeMap<PeerId, Exclusion> {
    let reason = |subject: &PeerId, e: &Exclusion| {
        let note = notes.get(&(e.by, *subject));
        note.filter(|_| e.how == How::Votes)
            .and_then(|n| reason_text(n))
    };
    let fill = |(s, e): (&PeerId, &Exclusion)| {
        let reason = reason(s, e);
        (
            *s,
            Exclusion {
                reason,
                ..e.clone()
            },
        )
    };
    excluded.iter().map(fill).collect()
}

fn ledger(
    root: PeerId,
    me: PeerId,
    replay: &Replay,
    all: &[Event],
    notes: &BTreeMap<(PeerId, PeerId), String>,
) -> Ledger {
    let mut admitted = replay.admitted.clone();
    admitted.extend(own_admits(me, replay, all));
    Ledger {
        admitted,
        excluded: with_reasons(&replay.excluded, notes),
        admissions: requests(root, replay, all),
        admins: replay.admins.clone(),
        closed: replay.closed.clone(),
        invited_as: BTreeMap::new(),
        standing: replay.standing.clone(),
    }
}

#[cfg(test)]
#[path = "closure_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "closure_reason_tests.rs"]
mod reason_tests;
