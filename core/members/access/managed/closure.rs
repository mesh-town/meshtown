//! The tally of an administered network: the pass over the timeline repeated until the set of pinned
//! exclusions stops growing, and the ledger built from the result.
//!
//! What it does: an exclusion of an admin voids that admin's earlier records, which can
//! void other exclusions. Every exclusion that took effect is pinned for the next pass and stays even if
//! its author is voided later, so the set only grows and the loop ends. The whole count is repeated
//! without the freezes that its result does not support, until it supports them all.
//! What it doesn't do: no I/O; the input is already parsed.

use std::collections::{BTreeMap, BTreeSet};

use crate::transport::net::PeerId;

use super::super::reason_text::reason_text;
use super::super::tally::{Admission, Exclusion, How, Ledger, TallyInput};
use super::events::{events_with, Act, Event, EventKey};
use super::former::{describe, note_held};
use super::frozen::{choose, violators};
use super::roles::Replay;

/// Computes the ledger of the node `input.me` in a network created by `input.root`.
pub fn tally(input: &TallyInput) -> Ledger {
    let root = input.root;
    let own = input.freezes.iter().filter(|f| f.author == root);
    let limit = own.count() + 1;
    let mut dropped = BTreeSet::new();
    let mut held = BTreeSet::new();
    let mut rounds = 0;
    loop {
        let in_force = choose(input, &dropped);
        let (all, late) = events_with(input, &in_force);
        let mut replay = settled(&all, root, &mut held);
        replay.leave_late(&late);
        let out = violators(&in_force, &replay);
        if out.is_empty() {
            describe(&mut replay, &in_force, &held, &all);
            return ledger(root, input.me, &replay, &all, &input.notes);
        }
        dropped.extend(out);
        rounds += 1;
        debug_assert!(rounds <= limit, "the freezes stopped dropping late");
    }
}

/// Repeats the pass until the pinned exclusions stop growing; adds the admins of each pass to `held`.
fn settled(events: &[Event], root: PeerId, held: &mut BTreeSet<PeerId>) -> Replay {
    let limit = events.iter().filter(|e| e.act == Act::Exclude).count() + 1;
    let mut pinned: BTreeSet<EventKey> = BTreeSet::new();
    let mut rounds = 0;
    loop {
        let replay = Replay::run(events, root, &pinned);
        note_held(held, &replay, events);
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
