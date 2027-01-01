//! Tests for the reconciliation session: two `ReplicaState`s of one replica on `tokio::io::duplex`, the handshake skipped.

use super::*;
use crate::members::sync::replica::entry::seal;
use crate::members::sync::replica::quota::NEW_NODE_STRANGERS;
use crate::transport::net::id::NodeSecret;
use crate::transport::net::replica::ReplicaId;
use crate::transport::net::sync_backend::Authors;
use std::collections::BTreeSet;
use std::sync::Arc;
use tokio::io::{duplex, split};

fn rid() -> ReplicaId {
    ReplicaId([1; 32])
}

fn secret(n: u8) -> NodeSecret {
    NodeSecret::from_bytes(&[n; 32])
}

fn put(n: u8, key: &[u8], value: &[u8], ts: u64) -> WireEntry {
    seal(&secret(n), &rid(), key, value, ts)
}

fn state_with(me: u8, items: Vec<WireEntry>) -> Mutex<ReplicaState> {
    let mut s = ReplicaState::new(rid(), secret(me).peer_id());
    for w in items {
        s.merge(w);
    }
    Mutex::new(s)
}

fn entries_of(s: &Mutex<ReplicaState>) -> Vec<WireEntry> {
    s.lock().unwrap().entries()
}

/// A session run: `a` dials, `b` accepts.
async fn exchange(
    a: &Mutex<ReplicaState>,
    b: &Mutex<ReplicaState>,
) -> (NetResult<SessionTally>, NetResult<SessionTally>) {
    exchange_known(a, b, None).await
}

/// A session run where both sides take the same set of known authors.
async fn exchange_known(
    a: &Mutex<ReplicaState>,
    b: &Mutex<ReplicaState>,
    known: Known,
) -> (NetResult<SessionTally>, NetResult<SessionTally>) {
    exchange_sides(a, known.clone(), b, known).await
}

/// A session run where each side has its own known authors.
async fn exchange_sides(
    a: &Mutex<ReplicaState>,
    of_a: Known,
    b: &Mutex<ReplicaState>,
    of_b: Known,
) -> (NetResult<SessionTally>, NetResult<SessionTally>) {
    let (x, y) = duplex(1 << 20);
    let (mut xr, mut xw) = split(x);
    let (mut yr, mut yw) = split(y);
    tokio::join!(
        dial(&mut xr, &mut xw, a, of_a),
        accept(&mut yr, &mut yw, b, of_b)
    )
}

#[tokio::test]
async fn fresh_pair_exchanges_everything() {
    let a = state_with(
        1,
        vec![
            put(1, b"a", b"1", 1),
            put(1, b"b", b"1", 2),
            put(1, b"c", b"1", 3),
        ],
    );
    let b = state_with(2, vec![put(3, b"x", b"1", 1), put(3, b"y", b"1", 2)]);
    let (da, ab) = exchange(&a, &b).await;
    let (da, ab) = (da.unwrap(), ab.unwrap());
    assert_eq!((da.sent, da.received), (3, 2));
    assert_eq!((ab.sent, ab.received), (2, 3));
    assert!(da.changed && ab.changed);
    assert_eq!(entries_of(&a).len(), 5);
    assert_eq!(entries_of(&a), entries_of(&b));
}

#[tokio::test]
async fn equal_states_send_nothing() {
    let items = vec![put(1, b"a", b"1", 1), put(2, b"b", b"1", 2)];
    let (a, b) = (state_with(1, items.clone()), state_with(2, items));
    let (da, ab) = exchange(&a, &b).await;
    let (da, ab) = (da.unwrap(), ab.unwrap());
    assert_eq!((da.sent, ab.sent), (0, 0));
    assert!(!da.changed && !ab.changed);
}

#[tokio::test]
async fn gap_below_max_repaired() {
    let (old, new) = (put(3, b"old", b"v", 5), put(3, b"new", b"v", 9));
    let a = state_with(1, vec![old.clone(), new.clone()]);
    let b = state_with(2, vec![new]);
    exchange(&a, &b).await.0.unwrap();
    assert!(entries_of(&b).contains(&old));
}

#[tokio::test]
async fn tombstone_overrides_live() {
    let a = state_with(1, vec![put(3, b"k", b"", 11)]);
    let b = state_with(2, vec![put(3, b"k", b"v", 10)]);
    exchange(&a, &b).await.0.unwrap();
    assert_eq!(entries_of(&b), vec![put(3, b"k", b"", 11)]);
}

#[tokio::test]
async fn bad_signature_dropped() {
    let mut bad = put(1, b"bad", b"v", 1);
    bad.value = b"x".to_vec();
    let a = state_with(1, vec![]);
    a.lock().unwrap().merge(bad);
    a.lock().unwrap().merge(put(1, b"good", b"v", 2));
    let b = state_with(2, vec![]);
    let (da, ab) = exchange(&a, &b).await;
    assert_eq!(da.unwrap().sent, 2);
    let ab = ab.unwrap();
    assert_eq!((ab.rejected, ab.received), (1, 1));
    assert_eq!(entries_of(&b), vec![put(1, b"good", b"v", 2)]);
}

#[tokio::test]
async fn own_entries_restored() {
    let a = state_with(1, vec![]);
    let b = state_with(2, vec![put(1, b"k", b"v", 100)]);
    exchange(&a, &b).await.0.unwrap();
    assert_eq!(entries_of(&a).len(), 1);
    assert!(a.lock().unwrap().next_ts_micros(b"k", 5, 0) > 100);
}

#[tokio::test]
async fn wrong_version_refused() {
    let (x, y) = duplex(1 << 16);
    let (_xr, mut xw) = split(x);
    let (mut yr, mut yw) = split(y);
    let b = state_with(2, vec![]);
    let bad = Frame::Summary {
        version: 2,
        writers: vec![],
    };
    write_framed(&mut xw, &bad, MAX_FRAME_BYTES).await.unwrap();
    let res = accept(&mut yr, &mut yw, &b, None).await;
    assert!(matches!(res, Err(NetError::Refused)), "{res:?}");
}

#[tokio::test]
async fn entry_limit_aborts() {
    let (x, y) = duplex(1 << 22);
    let (_xr, mut xw) = split(x);
    let (mut yr, mut yw) = split(y);
    let b = state_with(2, vec![]);
    let mut junk = put(1, &[b'k'; 600], b"v", 1);
    junk.key.truncate(513);
    let summary = Frame::Summary {
        version: PROTO_VERSION,
        writers: vec![],
    };
    write_framed(&mut xw, &summary, MAX_FRAME_BYTES)
        .await
        .unwrap();
    let pump = async {
        let batch = vec![junk; 50];
        for _ in 0..=(MAX_SESSION_ENTRIES / 50) {
            let sent = write_framed(&mut xw, &Frame::Entries(batch.clone()), MAX_FRAME_BYTES).await;
            if sent.is_err() {
                break;
            }
        }
    };
    let run = async move {
        let res = accept(&mut yr, &mut yw, &b, None).await;
        drop((yr, yw));
        res
    };
    let (res, ()) = tokio::join!(run, pump);
    assert!(matches!(res, Err(NetError::Refused)), "{res:?}");
}

fn authors(ids: BTreeSet<[u8; 32]>, learning: bool) -> Known {
    Some(Arc::new(Authors { ids, learning }))
}

/// The secret of the author number `n`, for tests with many authors.
fn many(n: u32) -> NodeSecret {
    let mut bytes = [0x5a; 32];
    bytes[..4].copy_from_slice(&n.to_be_bytes());
    NodeSecret::from_bytes(&bytes)
}

fn one_each(authors: std::ops::Range<u32>) -> Vec<WireEntry> {
    authors
        .map(|n| seal(&many(n), &rid(), b"k", b"v", 1))
        .collect()
}

#[tokio::test]
async fn summary_of_many_authors_still_syncs() {
    let a = state_with(1, one_each(0..1200));
    let b = state_with(2, one_each(1200..2400));
    let (da, ab) = exchange(&a, &b).await;
    assert_eq!(da.unwrap().received, 1200);
    assert_eq!(ab.unwrap().received, 1200);
    assert_eq!(entries_of(&a).len(), 2400);
    assert_eq!(entries_of(&a), entries_of(&b));
}

#[tokio::test]
async fn large_author_does_not_hold_back_the_others() {
    // The large author sorts first, so the order by author would send only its entries.
    let mut authors: Vec<NodeSecret> = (0..5).map(many).collect();
    authors.sort_by_key(|s| *s.peer_id().as_bytes());
    let author = *authors[0].peer_id().as_bytes();
    // No valid signature: the receiver drops these, but they count against the session limit.
    let large = (0..=MAX_SESSION_ENTRIES as u32).map(|i| WireEntry {
        author,
        key: i.to_be_bytes().to_vec(),
        value: vec![],
        ts_micros: 1,
        sig: [[0; 32]; 2],
    });
    let small = |s: &NodeSecret| seal(s, &rid(), b"k", b"v", 1);
    let held: Vec<WireEntry> = large.chain(authors[1..3].iter().map(small)).collect();
    let a = state_with(1, held);
    let b = state_with(2, authors[3..5].iter().map(small).collect());
    let (da, ab) = exchange(&a, &b).await;
    let (da, ab) = (da.unwrap(), ab.unwrap());
    assert_eq!(da.sent, MAX_SESSION_ENTRIES as u64);
    assert_eq!((ab.received, da.received), (2, 2));
}

#[tokio::test]
async fn entries_of_an_unknown_author_are_dropped() {
    let known: BTreeSet<[u8; 32]> = [3, 4].map(|n| *secret(n).peer_id().as_bytes()).into();
    let mut held = one_each(0..300);
    held.extend([put(3, b"k", b"v", 1), put(4, b"k", b"v", 1)]);
    let a = state_with(1, held);
    let b = state_with(2, vec![]);
    let (da, ab) = exchange_known(&a, &b, authors(known.clone(), false)).await;
    da.unwrap();
    let ab = ab.unwrap();
    assert_eq!((ab.received, ab.rejected), (258, 44));
    let got = entries_of(&b);
    let listed = |w: &&WireEntry| known.contains(&w.author);
    assert_eq!(got.iter().filter(listed).count(), 2);
    assert_eq!(got.len(), 2 + 256);
}

/// The acceptor reads `frames` as the other side writes them.
async fn accept_frames(frames: Vec<Frame>) -> NetResult<SessionTally> {
    let (x, y) = duplex(1 << 22);
    let (_xr, mut xw) = split(x);
    let (mut yr, mut yw) = split(y);
    let b = state_with(2, vec![]);
    for frame in frames {
        write_framed(&mut xw, &frame, MAX_FRAME_BYTES)
            .await
            .unwrap();
    }
    accept(&mut yr, &mut yw, &b, None).await
}

fn empty_sums(n: usize) -> Vec<WriterSum> {
    let sum = WriterSum {
        author: [0; 32],
        max_ts_micros: 0,
        count: 0,
        digest: [0; 32],
    };
    vec![sum; n]
}

#[tokio::test]
async fn summary_with_too_many_authors_is_refused() {
    let part = Frame::SummaryPart(empty_sums(800));
    let res = accept_frames(vec![part; MAX_SESSION_ENTRIES / 800 + 1]).await;
    assert!(matches!(res, Err(NetError::Refused)), "{res:?}");
}

#[tokio::test]
async fn summary_part_after_the_summary_is_refused() {
    let summary = Frame::Summary {
        version: PROTO_VERSION,
        writers: vec![],
    };
    let res = accept_frames(vec![summary, Frame::SummaryPart(empty_sums(1))]).await;
    assert!(
        matches!(&res, Err(NetError::Io(e)) if e.to_string() == "frame out of order"),
        "{res:?}"
    );
}

#[tokio::test]
async fn a_new_node_with_a_full_reserve_still_syncs() {
    // The creator is the one author that a new node knows.
    let creator = secret(3).peer_id();
    let learning = authors([*creator.as_bytes()].into(), true);
    let crowd = one_each(0..NEW_NODE_STRANGERS as u32 + 100);
    let (first, new) = (state_with(1, crowd), state_with(2, vec![]));
    let (x, y) = exchange_sides(&new, learning.clone(), &first, None).await;
    x.unwrap();
    y.unwrap();
    assert_eq!(entries_of(&new).len(), NEW_NODE_STRANGERS);
    let honest = state_with(4, vec![put(3, b"k", b"v", 1)]);
    let (x, y) = exchange_sides(&new, learning, &honest, None).await;
    x.unwrap();
    y.unwrap();
    assert!(entries_of(&new).contains(&put(3, b"k", b"v", 1)));
    assert!(new.lock().unwrap().summary().len() < MAX_SESSION_ENTRIES);
}
