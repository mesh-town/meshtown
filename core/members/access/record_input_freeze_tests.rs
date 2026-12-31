//! Tests of the freeze records in the tally input (`tally_input` in `record_input.rs`).

use super::super::freeze::{encode_parts, freeze_key, Decision, Freeze};
use super::super::record::support_tests::entry;
use super::super::record::RECORD_TIME_END_MICROS;
use super::*;
use crate::transport::net::contract::pid;

/// The freeze of node 2 by node 1 with `count` admissions.
fn freeze(count: u64) -> Freeze {
    let admit = |ts_micros| Decision {
        ts_micros,
        kind: AclKind::Admit,
        subject: pid(3),
    };
    Freeze {
        author: pid(1),
        subject: pid(2),
        by: pid(1),
        at_micros: 5_000,
        items: (1..=count).map(admit).collect(),
    }
}

/// The entry of one part of `freeze(count)`, written at `ts_micros`.
fn part(count: u64, number: u8, ts_micros: u64) -> ReplicaEntry {
    let value = encode_parts(&freeze(count), |_| false)
        .parts
        .swap_remove(usize::from(number));
    entry(pid(1), freeze_key(&pid(2), number), value, ts_micros)
}

fn input_of(entries: &[ReplicaEntry]) -> (TallyInput, usize) {
    tally_input(pid(9), pid(1), entries)
}

#[test]
fn a_whole_freeze_reaches_the_input() {
    let (input, ignored) = input_of(&[part(1, 0, 100)]);
    assert_eq!(input.freezes, [freeze(1)]);
    assert_eq!(ignored, 0);
    assert!(input.votes.is_empty() && input.powers.is_empty() && input.notes.is_empty());
}

#[test]
fn a_bad_part_counts_as_ignored() {
    let mut bad = part(1, 0, 100);
    bad.value = vec![9].into();
    let (input, ignored) = input_of(&[bad]);
    assert!(input.freezes.is_empty());
    assert_eq!(ignored, 1);
}

#[test]
fn a_withdrawn_part_is_not_ignored() {
    let (input, ignored) = input_of(&[entry(pid(1), freeze_key(&pid(2), 0), vec![], 100)]);
    assert!(input.freezes.is_empty());
    assert_eq!(ignored, 0);
}

#[test]
fn a_part_written_from_2100_is_ignored() {
    let (input, ignored) = input_of(&[part(1, 0, RECORD_TIME_END_MICROS)]);
    assert!(input.freezes.is_empty());
    assert_eq!(ignored, 1);
}

#[test]
fn an_incomplete_freeze_is_not_ignored() {
    let (input, ignored) = input_of(&[part(91, 0, 100)]);
    assert!(input.freezes.is_empty());
    assert_eq!(ignored, 0);
}
