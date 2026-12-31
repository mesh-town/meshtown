//! Tests of writing the freeze records (`freeze.rs`), and the helpers of the reading tests.

use super::super::record::support_tests::{base, base_bytes, entry, MADE_UNIX_LEB128};
use super::super::record::{parse_entry, Parsed};
use super::*;
use crate::transport::net::contract::pid;
use crate::transport::net::MAX_VALUE_BYTES;

pub(super) fn admit(ts_micros: u64) -> Decision {
    Decision {
        ts_micros,
        kind: AclKind::Admit,
        subject: pid(3),
    }
}

/// `count` admissions at the times `1..=count`.
pub(super) fn admits(count: u64) -> Vec<Decision> {
    (1..=count).map(admit).collect()
}

/// The freeze of node 2, written by node 1.
pub(super) fn freeze_of(items: Vec<Decision>) -> Freeze {
    Freeze {
        author: pid(1),
        subject: pid(2),
        by: pid(1),
        at_micros: 5_000,
        items,
    }
}

/// The replica entries of the parts of `freeze`, and the count of dropped decisions.
pub(super) fn entries_with(
    freeze: &Freeze,
    effective: impl Fn(&Decision) -> bool,
) -> (Vec<ReplicaEntry>, usize) {
    let encoded = encode_parts(freeze, effective);
    let as_entry = |(number, value): (usize, Vec<u8>)| {
        let key = freeze_key(&freeze.subject, number as u8);
        entry(freeze.author, key, value, 100)
    };
    let entries = encoded.parts.into_iter().enumerate().map(as_entry);
    (entries.collect(), encoded.dropped)
}

pub(super) fn entries_of(freeze: &Freeze) -> Vec<ReplicaEntry> {
    entries_with(freeze, |_| false).0
}

pub(super) fn read(entries: &[ReplicaEntry]) -> Vec<Freeze> {
    let part = |e| decode_part(e).expect("a good part");
    collect(entries.iter().filter_map(part).collect())
}

fn assert_round_trip(freeze: Freeze, parts: usize) {
    let entries = entries_of(&freeze);
    assert_eq!(entries.len(), parts);
    assert!(entries.iter().all(|e| e.value.len() <= MAX_VALUE_BYTES));
    assert_eq!(read(&entries), [freeze]);
}

#[test]
fn one_part_round_trip() {
    let kinds = [
        AclKind::Admit,
        AclKind::Exclude,
        AclKind::Grant,
        AclKind::Revoke,
    ];
    let mut items: Vec<Decision> = (1u64..)
        .zip(kinds)
        .map(|(ts, kind)| Decision { kind, ..admit(ts) })
        .collect();
    items.push(Decision {
        ts_micros: 9,
        kind: AclKind::Close,
        subject: pid(2),
    });
    assert_round_trip(freeze_of(items), 1);
}

#[test]
fn ninety_one_items_make_two_parts() {
    assert_round_trip(freeze_of(admits(90)), 1);
    assert_round_trip(freeze_of(admits(91)), 2);
}

#[test]
fn an_empty_freeze_is_one_part() {
    assert_round_trip(freeze_of(Vec::new()), 1);
}

#[test]
fn the_largest_part_fits_a_value() {
    let item = |seed| Decision {
        ts_micros: u64::MAX,
        kind: AclKind::Close,
        subject: pid(seed),
    };
    let freeze = Freeze {
        at_micros: u64::MAX,
        ..freeze_of((0..90).map(item).collect())
    };
    let encoded = encode_parts(&freeze, |_| false);
    assert_eq!(encoded.parts.len(), 1);
    assert!(encoded.parts[0].len() <= MAX_VALUE_BYTES);
}

#[test]
fn golden_bytes() {
    // The base point and its negation: the sign bit of the last byte is set.
    let mut other_bytes = base_bytes();
    other_bytes[31] |= 0x80;
    let other = PeerId::from_bytes(&other_bytes).unwrap();
    let exclude = Decision {
        ts_micros: 300,
        kind: AclKind::Exclude,
        subject: base(),
    };
    let freeze = Freeze {
        author: pid(1),
        subject: base(),
        by: other,
        at_micros: 1_792_400_000,
        items: vec![
            Decision {
                subject: other,
                ..admit(1)
            },
            exclude,
        ],
    };
    #[rustfmt::skip]
    let golden: Vec<u8> = [
        &[0x01][..], // version
        &base_bytes(), // subject
        &other_bytes, // by
        &MADE_UNIX_LEB128, // at_micros 1_792_400_000
        &[0xc0, 0x0c, 0x95, 0xa1, 0xf6, 0x0e, 0x6b, 0x64], // set
        &[0x00, 0x01], // part, parts
        &[0x02], // items: 2
        &[0x01], &other_bytes, &[0x01], // Admit of `other` at 1
        &[0x02], &base_bytes(), &[0xac, 0x02], // Exclude of the base at 300
    ]
    .concat();
    let encoded = encode_parts(&freeze, |_| false);
    assert_eq!(encoded.parts, std::slice::from_ref(&golden));
    let key = b"acl/freeze/5866666666666666666666666666666666666666666666666666666666666666/0";
    assert_eq!(freeze_key(&base(), 0), key.to_vec());
    let stored = entry(pid(1), key.to_vec(), golden, 100);
    assert_eq!(read(&[stored]), [freeze]);
}

#[test]
fn the_list_order_is_time_kind_subject() {
    let mut ids = [pid(3), pid(4)];
    ids.sort_by_key(|p| *p.as_bytes());
    let [low, high] = ids;
    let d = |ts_micros, kind, subject| Decision {
        ts_micros,
        kind,
        subject,
    };
    let want = vec![
        d(1, AclKind::Exclude, low),
        d(2, AclKind::Admit, low),
        d(3, AclKind::Admit, high),
        d(3, AclKind::Exclude, low),
        d(4, AclKind::Admit, low),
        d(4, AclKind::Admit, high),
    ];
    let mixed = freeze_of(want.iter().rev().copied().collect());
    assert_eq!(read(&entries_of(&mixed)), [freeze_of(want)]);
}

#[test]
fn items_are_sorted_and_unique() {
    let messy = freeze_of(vec![admit(3), admit(1), admit(2), admit(1)]);
    let (entries, dropped) = entries_with(&messy, |_| false);
    assert_eq!(entries, entries_of(&freeze_of(admits(3))));
    assert_eq!(dropped, 0);
}

/// Reads back 2 881 decisions; returns the list that stayed.
fn kept_of_2881(effective: impl Fn(&Decision) -> bool) -> Vec<Decision> {
    let (entries, dropped) = entries_with(&freeze_of(admits(2_881)), effective);
    assert_eq!((entries.len(), dropped), (32, 1));
    let items = read(&entries).remove(0).items;
    assert_eq!(items.len(), 2_880);
    items
}

#[test]
fn too_many_items_keep_the_effective_ones() {
    let items = kept_of_2881(|d| d.ts_micros == 1);
    assert_eq!(items[..2], [admit(1), admit(3)]);
}

#[test]
fn too_many_effective_items_keep_the_newest() {
    let items = kept_of_2881(|_| true);
    assert_eq!(items[..2], [admit(2), admit(3)]);
}

#[test]
fn freeze_key_is_foreign_to_parse_entry() {
    let stored = entries_of(&freeze_of(admits(1))).remove(0);
    assert_eq!(parse_entry(&stored), Parsed::Ignored(Ignored::ForeignKey));
}
