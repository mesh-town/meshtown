//! The part of `Standing` about former admins.
//!
//! What it does: notes who had the admin role in any pass, and fills the roles lost, the freezes in
//! force, the decisions of each admin and former admin, and the hidden former admins.
//! What it doesn't do: no choice of freezes and no tally of records.

use std::collections::BTreeSet;

use crate::transport::net::PeerId;

use super::super::freeze::Decision;
use super::super::record::{AclKind, Via};
use super::events::{Act, Event};
use super::frozen::InForce;
use super::roles::Replay;

/// Adds the nodes that had the admin role in this pass. A node that left and had a grant of an admin
/// counts too: a departure dated before the grant voids the grant.
pub(super) fn note_held(held: &mut BTreeSet<PeerId>, replay: &Replay, events: &[Event]) {
    let had = |p: &PeerId| replay.admins.contains(p) || replay.lost.contains_key(p);
    let departures = events.iter().filter(|e| e.act == Act::Left);
    let gone: BTreeSet<PeerId> = departures.map(|e| e.subject).collect();
    let granted = |e: &&Event| e.act == Act::Grant && gone.contains(&e.subject) && had(&e.author);
    held.extend(events.iter().filter(granted).map(|e| e.subject));
    held.extend(replay.admins.iter().copied());
    held.extend(replay.lost.keys().copied());
}

/// Fills the standing of the last pass. `events` are the events of that pass.
pub(super) fn describe(
    replay: &mut Replay,
    in_force: &InForce,
    held: &BTreeSet<PeerId>,
    events: &[Event],
) {
    let (root, admins) = (replay.root, &replay.admins);
    let former = replay.lost.iter().filter(|(p, _)| !admins.contains(p));
    let standing = &mut replay.standing;
    standing.lost = former.map(|(p, removal)| (*p, *removal)).collect();
    let frozen = in_force.iter().map(|(p, f)| (*p, (*f).clone()));
    standing.frozen = frozen.collect();
    let writers = held.iter().chain(in_force.keys());
    let decisions = writers.map(|p| (*p, decisions_of(*p, events, root)));
    standing.decisions = decisions.collect();
    let shown = |p: &PeerId| {
        // The creator is an admin until it leaves, and then it is in `lost`.
        let listed = standing.frozen.contains_key(p) || standing.lost.contains_key(p);
        listed || admins.contains(p)
    };
    standing.hidden = held.iter().copied().filter(|p| !shown(p)).collect();
}

/// The decisions of `author` in the order of a freeze.
fn decisions_of(author: PeerId, events: &[Event], root: PeerId) -> Vec<Decision> {
    let own = events.iter().filter(|e| e.author == author);
    let mut list: Vec<Decision> = own.filter_map(|e| decision(e, root)).collect();
    list.sort();
    list
}

/// `None` for a witness and for a record about the creator, which change nothing.
fn decision(e: &Event, root: PeerId) -> Option<Decision> {
    let kind = match e.act {
        Act::Admit => AclKind::Admit,
        Act::Grant => AclKind::Grant,
        Act::Revoke => AclKind::Revoke,
        Act::Exclude | Act::Left => AclKind::Exclude,
        Act::Close => AclKind::Close,
    };
    let idle = e.via == Via::Witness || (e.subject == root && e.act != Act::Close);
    (!idle).then_some(Decision {
        ts_micros: e.ts,
        kind,
        subject: e.subject,
    })
}
