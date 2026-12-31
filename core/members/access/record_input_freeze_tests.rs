//! Tests of the freeze records in the tally input (`tally_input` in `record_input.rs`).

use super::super::freeze::{encode_parts, freeze_key, Decision, Freeze};
use super::super::record::support_tests::admit_of;
use super::super::record::support_tests::entry;
use super::super::record::RECORD_TIME_END_MICROS;
use super::super::record::{encode, key_for, AclValue};
use super::super::tally::tally;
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

/// The entry of a record of `kind` about `subject`, written by `author` at `ts_micros`.
fn record(author: u8, kind: AclKind, subject: u8, ts_micros: u64) -> ReplicaEntry {
    let subject = pid(subject);
    let value = AclValue {
        kind,
        ..admit_of(subject)
    };
    let key = key_for(kind, &subject);
    entry(pid(author), key, encode(&value), ts_micros)
}

#[test]
fn a_written_freeze_changes_the_ledger() {
    // given: the creator 1 admits 2 and 3, gives 2 the role and takes it; 2 then dates a grant back
    use AclKind::{Admit, Grant, Revoke};
    let mut entries = vec![
        record(1, Admit, 2, 1_000),
        record(1, Admit, 3, 1_000),
        record(1, Grant, 2, 2_000),
        record(2, Grant, 3, 3_000),
        record(1, Revoke, 2, 5_000),
    ];
    let parts = encode_parts(&freeze(91), |_| false).parts;
    let part_entry = |(n, value): (usize, &Vec<u8>)| {
        entry(pid(1), freeze_key(&pid(2), n as u8), value.clone(), 6_000)
    };
    let written: Vec<ReplicaEntry> = parts.iter().enumerate().map(part_entry).collect();
    let is_admin = |entries: &[ReplicaEntry]| {
        let (input, ignored) = tally_input(pid(1), pid(1), entries);
        assert_eq!(ignored, 0);
        tally(&input).is_admin(&pid(3))
    };
    // then: with a part missing the grant counts
    entries.push(written[0].clone());
    assert!(is_admin(&entries));
    // and with all parts it does not
    entries.extend_from_slice(&written[1..]);
    assert!(!is_admin(&entries));
}
