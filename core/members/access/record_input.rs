//! Builds the tally input from the entries of the shared list. Pure functions; the record format
//! itself is in `record.rs`.

use std::collections::BTreeMap;

use crate::transport::net::{PeerId, ReplicaEntry};

use super::authority::{power_of, PowerIn};
use super::freeze::{collect, decode_part, Part, FREEZE_PREFIX};
use super::record::{exclude_key, parse_entry, AclKind, Parsed, RECORD_TIME_END_MICROS};
use super::tally::{TallyInput, VoteIn};

/// Builds the tally input from the entries of the shared list: live records of power and exclusions
/// plus the tombstone of an own self-exclusion (leaving is irreversible), and the whole freezes.
/// Returns the count of ignored entries; an entry from `RECORD_TIME_END_MICROS` on is one of them.
pub fn tally_input(root: PeerId, me: PeerId, entries: &[ReplicaEntry]) -> (TallyInput, usize) {
    let mut input = TallyInput {
        me,
        root,
        votes: Vec::new(),
        powers: Vec::new(),
        notes: BTreeMap::new(),
        freezes: Vec::new(),
    };
    let mut parts = Vec::new();
    let mut ignored = 0;
    for e in entries {
        ignored += absorb(&mut input, &mut parts, e);
    }
    input.freezes = collect(parts);
    (input, ignored)
}

/// Adds the record of power an entry carries, if any; a withdrawn one is absent.
fn push_power(input: &mut TallyInput, parsed: &Parsed) {
    let Parsed::Record {
        author,
        ts_micros,
        value,
    } = parsed
    else {
        return;
    };
    let Some(power) = power_of(value.kind, value.via) else {
        return;
    };
    input.powers.push(PowerIn {
        author: *author,
        power,
        subject: value.subject,
        ts_micros: *ts_micros,
    });
}

/// Keeps the part of a freeze an entry carries, if any; returns 1 when the entry is ignored.
fn absorb_part(parts: &mut Vec<Part>, e: &ReplicaEntry) -> usize {
    match decode_part(e) {
        Ok(part) => {
            parts.extend(part);
            0
        }
        Err(_) => 1,
    }
}

/// Adds one entry to the input; returns 1 when the entry is ignored.
fn absorb(input: &mut TallyInput, parts: &mut Vec<Part>, e: &ReplicaEntry) -> usize {
    if e.ts_micros >= RECORD_TIME_END_MICROS {
        return 1;
    }
    if e.key.starts_with(FREEZE_PREFIX) {
        return absorb_part(parts, e);
    }
    let parsed = parse_entry(e);
    push_power(input, &parsed);
    match parsed {
        Parsed::Ignored(_) => 1,
        Parsed::Record {
            author,
            ts_micros,
            value,
        } if value.kind == AclKind::Exclude => {
            input.votes.push(VoteIn {
                voter: author,
                subject: value.subject,
                ts_micros,
            });
            input.notes.insert((author, value.subject), value.note);
            0
        }
        Parsed::Withdrawn { author, key } if key == exclude_key(&author) => {
            input.votes.push(VoteIn {
                voter: author,
                subject: author,
                ts_micros: e.ts_micros,
            });
            0
        }
        _ => 0,
    }
}

#[cfg(test)]
#[path = "record_input_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "record_input_freeze_tests.rs"]
mod freeze_tests;
