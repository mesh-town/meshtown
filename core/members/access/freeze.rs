//! Format of the freeze records: the decisions of a former admin, kept by the creator of the town.
//! Pure functions; no replica, no clock, no I/O.
//!
//! A freeze is split into parts, one entry each, under `acl/freeze/<subject hex>/<part>`. The value is
//! `[FREEZE_VALUE_VERSION] ++ postcard(Body)`; the fields of `Body` and `Item` are frozen in order
//! and there are no tail bytes. `set` is one hash over the header and the whole list: it ties the
//! parts of one freeze together.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::transport::net::{PeerId, ReplicaEntry};

use super::record::{AclKind, Ignored, RECORD_TIME_END_MICROS};
use super::record_keys::key_with;

/// Prefix of the freeze records.
pub const FREEZE_PREFIX: &[u8] = b"acl/freeze/";
/// Version byte of the value layout.
pub const FREEZE_VALUE_VERSION: u8 = 1;
/// Most decisions in one part: the value stays within the replica limit.
pub const MAX_PART_ITEMS: usize = 90;
/// Most parts of one freeze.
pub const MAX_PARTS: u8 = 32;
const MAX_ITEMS: usize = MAX_PART_ITEMS * MAX_PARTS as usize;

/// One decision of the former admin. The field order gives the list order: time, kind, subject.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Decision {
    pub ts_micros: u64,
    pub kind: AclKind,
    pub subject: PeerId,
}

/// The decisions of the former admin `subject`, written by `author`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Freeze {
    pub author: PeerId,
    pub subject: PeerId,
    /// Who took the role away.
    pub by: PeerId,
    /// When the role was taken away.
    pub at_micros: u64,
    pub items: Vec<Decision>,
}

/// The values of the parts in part order, and the count of decisions that did not fit.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EncodedFreeze {
    pub parts: Vec<Vec<u8>>,
    pub dropped: usize,
}

/// The fields that all parts of one freeze share.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Head {
    subject: PeerId,
    by: PeerId,
    at_micros: u64,
    set: [u8; 8],
    parts: u8,
}

/// One decoded part.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    author: PeerId,
    head: Head,
    part: u8,
    items: Vec<Decision>,
}

#[derive(Serialize, Deserialize)]
struct Body {
    subject: [u8; 32],
    by: [u8; 32],
    at_micros: u64,
    set: [u8; 8],
    part: u8,
    parts: u8,
    items: Vec<Item>,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
struct Item {
    kind: u8,
    subject: [u8; 32],
    ts_micros: u64,
}

/// Key `acl/freeze/<hex>/<part>`.
pub fn freeze_key(subject: &PeerId, part: u8) -> Vec<u8> {
    let mut key = key_with(FREEZE_PREFIX, subject);
    key.extend_from_slice(format!("/{part}").as_bytes());
    key
}

/// Strict key parse: the exact form `freeze_key` produces, nothing else.
pub(super) fn parse_freeze_key(key: &[u8]) -> Option<(PeerId, u8)> {
    let rest = std::str::from_utf8(key.strip_prefix(FREEZE_PREFIX)?).ok()?;
    let (hex, number) = rest.split_once('/')?;
    let subject: PeerId = hex.parse().ok()?;
    let part: u8 = number.parse().ok()?;
    (part < MAX_PARTS && freeze_key(&subject, part) == key).then_some((subject, part))
}

fn item_of(d: &Decision) -> Item {
    Item {
        kind: d.kind as u8,
        subject: *d.subject.as_bytes(),
        ts_micros: d.ts_micros,
    }
}

fn set_of(subject: &PeerId, by: &PeerId, at_micros: u64, items: &[Decision]) -> [u8; 8] {
    let list: Vec<Item> = items.iter().map(item_of).collect();
    let bytes = postcard::to_stdvec(&(subject.as_bytes(), by.as_bytes(), at_micros, list))
        .expect("the list has no serialization errors");
    let mut set = [0; 8];
    set.copy_from_slice(&blake3::hash(&bytes).as_bytes()[..8]);
    set
}

/// Sorted unique decisions that fit: the effective ones first, then the others, newest first.
fn fitting(items: &[Decision], effective: impl Fn(&Decision) -> bool) -> (Vec<Decision>, usize) {
    let mut list = items.to_vec();
    list.sort();
    list.dedup();
    let total = list.len();
    list.reverse();
    list.sort_by_key(|d| !effective(d));
    list.truncate(MAX_ITEMS);
    list.sort();
    let dropped = total - list.len();
    (list, dropped)
}

fn encode_body(body: &Body) -> Vec<u8> {
    let mut out = vec![FREEZE_VALUE_VERSION];
    out.extend(postcard::to_stdvec(body).expect("Body has no serialization errors"));
    out
}

/// The values of the parts of `freeze`; the author is not written. An empty list gives one part.
/// It does not check the input: `decode_part` rejects a time from 2100 on, another kind or a closing
/// of another node.
pub fn encode_parts(freeze: &Freeze, effective: impl Fn(&Decision) -> bool) -> EncodedFreeze {
    let (list, dropped) = fitting(&freeze.items, effective);
    let set = set_of(&freeze.subject, &freeze.by, freeze.at_micros, &list);
    let parts = list.len().div_ceil(MAX_PART_ITEMS).max(1) as u8;
    let part_value = |part: u8| {
        let skipped = usize::from(part) * MAX_PART_ITEMS;
        let chunk = list.iter().skip(skipped).take(MAX_PART_ITEMS);
        encode_body(&Body {
            subject: *freeze.subject.as_bytes(),
            by: *freeze.by.as_bytes(),
            at_micros: freeze.at_micros,
            set,
            part,
            parts,
            items: chunk.map(item_of).collect(),
        })
    };
    EncodedFreeze {
        parts: (0..parts).map(part_value).collect(),
        dropped,
    }
}

fn decode_body(value: &[u8]) -> Result<Body, Ignored> {
    let rest = value
        .strip_prefix(&[FREEZE_VALUE_VERSION])
        .ok_or(Ignored::BadVersion)?;
    let (body, tail) = postcard::take_from_bytes::<Body>(rest).map_err(|_| Ignored::Malformed)?;
    if !tail.is_empty() {
        return Err(Ignored::TrailingBytes);
    }
    Ok(body)
}

fn peer(bytes: &[u8; 32]) -> Result<PeerId, Ignored> {
    PeerId::from_bytes(bytes).map_err(|_| Ignored::BadSubject)
}

/// The kinds that a freeze can hold.
fn decision_kind(kind: u8) -> Result<AclKind, Ignored> {
    use AclKind::{Admit, Close, Exclude, Grant, Revoke};
    [Admit, Exclude, Grant, Revoke, Close]
        .into_iter()
        .find(|k| *k as u8 == kind)
        .ok_or(Ignored::UnknownKind)
}

/// The body with its node ids and kinds read.
fn typed(author: PeerId, body: &Body) -> Result<Part, Ignored> {
    let head = Head {
        subject: peer(&body.subject)?,
        by: peer(&body.by)?,
        at_micros: body.at_micros,
        set: body.set,
        parts: body.parts,
    };
    let subjects: Vec<PeerId> = body
        .items
        .iter()
        .map(|i| peer(&i.subject))
        .collect::<Result<_, _>>()?;
    let decision = |(item, subject): (&Item, PeerId)| {
        Ok(Decision {
            ts_micros: item.ts_micros,
            kind: decision_kind(item.kind)?,
            subject,
        })
    };
    let items = body.items.iter().zip(subjects).map(decision);
    Ok(Part {
        author,
        head,
        part: body.part,
        items: items.collect::<Result<_, Ignored>>()?,
    })
}

/// The limits of the numbers of a part.
fn within_limits(p: &Part) -> bool {
    let early = |ts: u64| ts < RECORD_TIME_END_MICROS;
    // A closing is always about its own author, the former admin.
    let own_close = |d: &Decision| d.kind != AclKind::Close || d.subject == p.head.subject;
    (1..=MAX_PARTS).contains(&p.head.parts)
        && p.part < p.head.parts
        && p.items.len() <= MAX_PART_ITEMS
        && early(p.head.at_micros)
        && p.items.iter().all(|d| early(d.ts_micros) && own_close(d))
}

/// Reads one part; `Ok(None)` is a withdrawn one. Does not check the time of the entry.
pub fn decode_part(e: &ReplicaEntry) -> Result<Option<Part>, Ignored> {
    let (subject, number) = parse_freeze_key(&e.key).ok_or(Ignored::ForeignKey)?;
    if e.is_tombstone() {
        return Ok(None);
    }
    let part = typed(e.author, &decode_body(&e.value)?)?;
    if part.head.subject != subject || part.part != number {
        return Err(Ignored::KeyMismatch);
    }
    within_limits(&part)
        .then_some(Some(part))
        .ok_or(Ignored::Malformed)
}

/// The whole freeze of one author about one node, if part 0 and all parts it names agree.
fn whole(parts: &BTreeMap<u8, Part>) -> Option<Freeze> {
    let first = parts.get(&0)?;
    let head = first.head;
    let mut items: Vec<Decision> = Vec::new();
    for number in 0..head.parts {
        let part = parts.get(&number).filter(|p| p.head == head)?;
        items.extend_from_slice(&part.items);
    }
    // A list out of order or with a repeat never equals what the next write of it would give.
    let ordered = items.windows(2).all(|w| w[0] < w[1]);
    let same_set = set_of(&head.subject, &head.by, head.at_micros, &items) == head.set;
    (ordered && same_set).then_some(Freeze {
        author: first.author,
        subject: head.subject,
        by: head.by,
        at_micros: head.at_micros,
        items,
    })
}

/// The whole freezes among the parts, ordered by (author, subject).
pub fn collect(parts: Vec<Part>) -> Vec<Freeze> {
    let mut groups: BTreeMap<(PeerId, PeerId), BTreeMap<u8, Part>> = BTreeMap::new();
    for part in parts {
        let group = groups.entry((part.author, part.head.subject)).or_default();
        group.insert(part.part, part);
    }
    groups.values().filter_map(whole).collect()
}

#[cfg(test)]
#[path = "freeze_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "freeze_read_tests.rs"]
mod read_tests;
