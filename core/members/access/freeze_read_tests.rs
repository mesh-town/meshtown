//! Tests of reading the freeze records (`decode_part` and `collect` in `freeze.rs`).

use super::super::record::support_tests::{entry, off_curve};
use super::tests::{admit, admits, entries_of, freeze_of, read};
use super::*;
use crate::transport::net::contract::pid;

/// The body of a stored part.
fn body_of(e: &ReplicaEntry) -> Body {
    decode_body(&e.value).expect("a good body")
}

/// The same entry with a changed body.
fn changed(e: &ReplicaEntry, change: impl FnOnce(&mut Body)) -> ReplicaEntry {
    let mut body = body_of(e);
    change(&mut body);
    entry(e.author, e.key.clone(), encode_body(&body), e.ts_micros)
}

#[test]
fn missing_part_means_no_freeze() {
    let entries = entries_of(&freeze_of(admits(181)));
    assert_eq!(entries.len(), 3);
    assert!(read(&entries[1..]).is_empty());
    assert!(read(&entries[..2]).is_empty());
    // The second part is absent even when `set` fits the list of the first one.
    let short = changed(&hand_part(&admits(2)), |b| b.parts = 2);
    assert!(read(&[short]).is_empty());
}

#[test]
fn parts_of_two_sets_do_not_mix() {
    let entries = entries_of(&freeze_of(admits(91)));
    let changes: [fn(&mut Body); 4] = [
        |b| b.by = *pid(4).as_bytes(),
        |b| b.at_micros += 1,
        |b| b.set[0] ^= 1,
        |b| b.parts = 3,
    ];
    for change in changes {
        let second = changed(&entries[1], change);
        assert!(read(&[entries[0].clone(), second]).is_empty());
    }
    // The subject is part of the key: the second part then belongs to another freeze.
    let other = Freeze {
        subject: pid(4),
        ..freeze_of(admits(91))
    };
    let second = entries_of(&other).remove(1);
    assert!(read(&[entries[0].clone(), second]).is_empty());
}

/// One part with the given list, in the given order, and a `set` that fits it.
fn hand_part(items: &[Decision]) -> ReplicaEntry {
    let freeze = freeze_of(Vec::new());
    changed(&entries_of(&freeze)[0], |b| {
        b.items = items.iter().map(item_of).collect();
        b.set = set_of(&freeze.subject, &freeze.by, freeze.at_micros, items);
    })
}

#[test]
fn a_wrong_set_means_no_freeze() {
    let good = hand_part(&admits(2));
    assert_eq!(read(std::slice::from_ref(&good)), [freeze_of(admits(2))]);
    assert!(read(&[changed(&good, |b| b.set[7] ^= 1)]).is_empty());
}

#[test]
fn an_unsorted_or_repeated_list_means_no_freeze() {
    assert!(read(&[hand_part(&[admit(2), admit(1)])]).is_empty());
    assert!(read(&[hand_part(&[admit(1), admit(1)])]).is_empty());
}

#[test]
fn extra_parts_are_not_read() {
    let long = entries_of(&freeze_of(admits(91)));
    let short = entries_of(&freeze_of(admits(1))).remove(0);
    assert_eq!(read(&[short, long[1].clone()]), [freeze_of(admits(1))]);
}

#[test]
fn freezes_of_two_authors_stay_apart() {
    let first = freeze_of(admits(91));
    let second = Freeze {
        author: pid(4),
        ..freeze_of(admits(2))
    };
    let entries = [entries_of(&first), entries_of(&second)].concat();
    let mut want = [first, second];
    want.sort_by_key(|f| (f.author, f.subject));
    assert_eq!(read(&entries), want);
}

#[test]
fn the_entry_order_does_not_matter() {
    let other = Freeze {
        subject: pid(4),
        ..freeze_of(admits(2))
    };
    let mut entries = [entries_of(&freeze_of(admits(181))), entries_of(&other)].concat();
    let straight = read(&entries);
    entries.reverse();
    assert_eq!(straight.len(), 2);
    assert_eq!(read(&entries), straight);
}

/// The good one-decision part of the freeze of node 2.
fn good() -> ReplicaEntry {
    entries_of(&freeze_of(admits(1))).remove(0)
}

fn with_value(change: impl FnOnce(&mut Vec<u8>)) -> ReplicaEntry {
    let mut e = good();
    let mut value = e.value.to_vec();
    change(&mut value);
    e.value = value.into();
    e
}

fn with_body(change: impl FnOnce(&mut Body)) -> ReplicaEntry {
    changed(&good(), change)
}

fn with_key(key: Vec<u8>) -> ReplicaEntry {
    ReplicaEntry { key, ..good() }
}

#[test]
fn bad_part_is_ignored() {
    use Ignored::*;
    let end = RECORD_TIME_END_MICROS;
    let cases = [
        ("version", with_value(|v| v[0] = 2), BadVersion),
        ("cut", with_value(|v| v.truncate(v.len() - 1)), Malformed),
        ("tail", with_value(|v| v.push(0)), TrailingBytes),
        (
            "subject",
            with_body(|b| b.subject = off_curve()),
            BadSubject,
        ),
        ("by", with_body(|b| b.by = off_curve()), BadSubject),
        (
            "item",
            with_body(|b| b.items[0].subject = off_curve()),
            BadSubject,
        ),
        ("block", with_body(|b| b.items[0].kind = 3), UnknownKind),
        ("boot", with_body(|b| b.items[0].kind = 4), UnknownKind),
        (
            "other subject",
            with_body(|b| b.subject = *pid(4).as_bytes()),
            KeyMismatch,
        ),
        (
            "other part",
            with_body(|b| (b.part, b.parts) = (1, 2)),
            KeyMismatch,
        ),
        ("no parts", with_body(|b| b.parts = 0), Malformed),
        ("33 parts", with_body(|b| b.parts = 33), Malformed),
        (
            "91 items",
            with_body(|b| b.items = vec![b.items[0]; 91]),
            Malformed,
        ),
        (
            "item time",
            with_body(|b| b.items[0].ts_micros = end),
            Malformed,
        ),
        ("time", with_body(|b| b.at_micros = end), Malformed),
        ("close", with_body(|b| b.items[0].kind = 8), Malformed),
    ];
    for (name, e, why) in cases {
        assert_eq!(decode_part(&e), Err(why), "{name}");
    }
}

#[test]
fn a_part_number_outside_its_parts_is_malformed() {
    let e = ReplicaEntry {
        key: freeze_key(&pid(2), 1),
        ..with_body(|b| b.part = 1)
    };
    assert_eq!(decode_part(&e), Err(Ignored::Malformed));
}

#[test]
fn times_below_2100_are_read() {
    let last = RECORD_TIME_END_MICROS - 1;
    let e = with_body(|b| {
        b.at_micros = last;
        b.items[0].ts_micros = last;
    });
    assert!(matches!(decode_part(&e), Ok(Some(_))));
}

#[test]
fn a_key_of_another_form_is_foreign() {
    let hex = pid(2).to_string();
    let upper = hex.to_uppercase();
    let tails = [
        format!("{hex}/32"),
        format!("{hex}/01"),
        format!("{hex}/+1"),
        format!("{hex}/"),
        hex.clone(),
        format!("{upper}/0"),
    ];
    for tail in tails {
        let key = [FREEZE_PREFIX, tail.as_bytes()].concat();
        let stored = with_key(key.clone());
        assert_eq!(decode_part(&stored), Err(Ignored::ForeignKey), "{tail}");
        let withdrawn = entry(pid(1), key, Vec::new(), 100);
        assert_eq!(decode_part(&withdrawn), Err(Ignored::ForeignKey), "{tail}");
    }
}

#[test]
fn a_withdrawn_part_reads_as_nothing() {
    let withdrawn = entry(pid(1), freeze_key(&pid(2), 31), Vec::new(), 100);
    assert_eq!(decode_part(&withdrawn), Ok(None));
}
