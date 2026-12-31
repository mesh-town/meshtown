//! The timeline of an administered network: records of power and exclusion votes as one ordered list.
//!
//! What it does: turns the tally input into events sorted by a total order that does not depend on the
//! order of the input. The events of a frozen node come from its freeze, not from its live records.
//! What it doesn't do: no judgement whether an event counts; that is `roles.rs`.

use crate::transport::net::PeerId;

use super::super::authority::{Power, PowerIn};
use super::super::freeze::Decision;
use super::super::record::{AclKind, Via};
use super::super::tally::{TallyInput, VoteIn};
use super::frozen::InForce;

/// What an event does. The order is the order of events at one instant: an admission goes before an
/// exclusion (the removal wins), the closing goes last.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Act {
    Admit,
    Grant,
    Revoke,
    Exclude,
    Left,
    Close,
}

/// A record placed on the timeline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Event {
    pub(super) ts: u64,
    pub(super) act: Act,
    pub(super) author: PeerId,
    pub(super) subject: PeerId,
    pub(super) via: Via,
}

/// Identity of an event in the total order.
pub(super) type EventKey = (u64, Act, PeerId, PeerId);

impl Event {
    pub(super) fn key(&self) -> EventKey {
        (self.ts, self.act, self.author, self.subject)
    }
}

fn of_power(p: &PowerIn) -> Event {
    let (act, via) = match p.power {
        Power::Admit(via) => (Act::Admit, via),
        Power::Grant => (Act::Grant, Via::None),
        Power::Revoke => (Act::Revoke, Via::None),
        Power::Close => (Act::Close, Via::None),
    };
    Event {
        ts: p.ts_micros,
        act,
        author: p.author,
        subject: p.subject,
        via,
    }
}

/// A vote of a node about itself is a departure, about another node an exclusion.
fn of_vote(v: &VoteIn) -> Event {
    let act = if v.voter == v.subject {
        Act::Left
    } else {
        Act::Exclude
    };
    Event {
        ts: v.ts_micros,
        act,
        author: v.voter,
        subject: v.subject,
        via: Via::None,
    }
}

/// The event of a frozen decision; `None` for a kind that a freeze does not hold.
fn of_decision(author: PeerId, d: &Decision) -> Option<Event> {
    let act = match d.kind {
        AclKind::Admit => Act::Admit,
        AclKind::Grant => Act::Grant,
        AclKind::Revoke => Act::Revoke,
        AclKind::Exclude if d.subject == author => Act::Left,
        AclKind::Exclude => Act::Exclude,
        AclKind::Close => Act::Close,
        AclKind::Block | AclKind::Boot => return None,
    };
    Some(Event {
        ts: d.ts_micros,
        act,
        author,
        subject: d.subject,
        via: Via::None,
    })
}

fn ordered(mut all: Vec<Event>) -> Vec<Event> {
    all.sort_by_key(Event::key);
    all.dedup_by_key(|e| e.key());
    all
}

/// The live departure of a frozen node that its freeze does not hold.
fn is_late(e: &Event, in_force: &InForce) -> bool {
    let frozen = in_force.get(&e.author);
    let left = |d: &Decision| d.kind == AclKind::Exclude && d.subject == e.author;
    e.act == Act::Left && frozen.is_some_and(|f| !f.items.iter().any(left))
}

/// The timeline with the freezes in force, and the late departures of the frozen nodes, which count
/// after the whole timeline.
pub(super) fn events_with(input: &TallyInput, in_force: &InForce) -> (Vec<Event>, Vec<Event>) {
    let powers = input.powers.iter().map(of_power);
    let live = powers.chain(input.votes.iter().map(of_vote));
    let (replaced, mut all): (Vec<Event>, Vec<Event>) =
        live.partition(|e| in_force.contains_key(&e.author));
    for (subject, freeze) in in_force {
        let items = freeze.items.iter();
        all.extend(items.filter_map(|d| of_decision(*subject, d)));
    }
    let late = replaced.into_iter().filter(|e| is_late(e, in_force));
    (ordered(all), ordered(late.collect()))
}

/// All events of the input in timeline order, without freezes.
#[cfg(test)]
pub(super) fn events(input: &TallyInput) -> Vec<Event> {
    events_with(input, &InForce::new()).0
}
