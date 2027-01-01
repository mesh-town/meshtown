//! Tests for the limits on the entries of other nodes. The signature check is before the limits, so
//! the entries here have no signature.

use super::*;
use crate::members::sync::replica::state::ReplicaState;
use crate::transport::net::id::NodeSecret;
use crate::transport::net::replica::ReplicaId;
use crate::transport::net::sync_backend::Authors;

const MIB: usize = 1024 * 1024;

fn peer(n: u8) -> PeerId {
    NodeSecret::from_bytes(&[n; 32]).peer_id()
}

fn state() -> ReplicaState {
    ReplicaState::new(ReplicaId([1; 32]), peer(1))
}

fn known(authors: &[u8]) -> Known {
    Some(Arc::new(Authors {
        ids: authors.iter().map(|n| *peer(*n).as_bytes()).collect(),
        learning: false,
    }))
}

/// An entry of `author` that costs `cost` bytes; the key is `k` and the number.
fn entry(author: PeerId, key: u32, cost: usize, ts: u64) -> WireEntry {
    let key = key.to_be_bytes().to_vec();
    WireEntry {
        author: *author.as_bytes(),
        value: vec![7; cost - key.len() - ENTRY_OVERHEAD],
        key,
        ts_micros: ts,
        sig: [[0; 32]; 2],
    }
}

/// The smallest entry: an empty value removes the key.
fn removal(author: PeerId, key: u32, ts: u64) -> WireEntry {
    entry(author, key, 4 + ENTRY_OVERHEAD, ts)
}

fn offer(s: &mut ReplicaState, known: &Known, w: WireEntry) -> Merged {
    let mut intake = s.intake(known.clone());
    s.merge_limited(w, &mut intake)
}

#[test]
fn one_author_stops_at_its_limit() {
    let (mut s, who) = (state(), known(&[2]));
    for key in 0..8 {
        assert_eq!(
            offer(&mut s, &who, entry(peer(2), key, MIB, 1)),
            Merged::Changed
        );
    }
    let over = entry(peer(2), 8, 300, 1);
    assert_eq!(offer(&mut s, &who, over), Merged::Refused);
}

#[test]
fn strangers_share_a_byte_limit() {
    let (mut s, who) = (state(), known(&[2]));
    let half = MAX_STRANGER_BYTES / 2;
    assert_eq!(
        offer(&mut s, &who, entry(peer(3), 0, half, 1)),
        Merged::Changed
    );
    assert_eq!(
        offer(&mut s, &who, entry(peer(4), 0, half, 1)),
        Merged::Changed
    );
    let over = entry(peer(5), 0, 300, 1);
    assert_eq!(offer(&mut s, &who, over), Merged::Refused);
    assert_eq!(
        offer(&mut s, &who, entry(peer(2), 0, 300, 1)),
        Merged::Changed
    );
}

#[test]
fn strangers_are_limited_by_count_in_one_batch_and_after() {
    let (mut s, who) = (state(), known(&[2]));
    let stranger = |n: usize| {
        let mut w = removal(peer(3), 0, 1);
        w.author[..8].copy_from_slice(&n.to_be_bytes());
        w
    };
    let mut intake = s.intake(who.clone());
    for n in 0..MAX_STRANGERS {
        assert_eq!(s.merge_limited(stranger(n), &mut intake), Merged::Changed);
    }
    let over = stranger(MAX_STRANGERS);
    assert_eq!(s.merge_limited(over.clone(), &mut intake), Merged::Refused);
    assert_eq!(offer(&mut s, &who, over), Merged::Refused);
    let mut again = stranger(0);
    again.key = b"next".to_vec();
    assert_eq!(offer(&mut s, &who, again), Merged::Changed);
}

#[test]
fn smaller_entry_and_removal_pass_at_the_full_limit() {
    let (mut s, who) = (state(), known(&[2]));
    for author in [peer(2), peer(3)] {
        let full = if author == peer(2) { 8 } else { 1 };
        for key in 0..full {
            s.merge(entry(author, key, MIB, 1));
        }
        let smaller = entry(author, 0, MIB - 1, 2);
        assert_eq!(offer(&mut s, &who, smaller), Merged::Changed);
        assert_eq!(offer(&mut s, &who, removal(author, 0, 3)), Merged::Changed);
    }
}

#[test]
fn a_larger_replacement_over_the_limit_is_refused() {
    let (mut s, who) = (state(), known(&[2]));
    for key in 0..8 {
        s.merge(entry(peer(2), key, MIB, 1));
    }
    let larger = entry(peer(2), 0, MIB + 1, 2);
    assert_eq!(offer(&mut s, &who, larger), Merged::Refused);
}

#[test]
fn an_older_entry_is_kept_not_refused() {
    let (mut s, who) = (state(), known(&[2]));
    for key in 0..8 {
        s.merge(entry(peer(2), key, MIB, 5));
    }
    assert_eq!(offer(&mut s, &who, removal(peer(2), 0, 4)), Merged::Kept);
}

#[test]
fn own_entries_have_no_limit() {
    let mut s = state();
    let me = peer(1);
    for key in 0..10 {
        let w = entry(me, key, MIB, 1);
        assert_eq!(offer(&mut s, &known(&[2]), w), Merged::Changed);
    }
}

#[test]
fn without_known_authors_there_is_no_reserve() {
    let mut s = state();
    for key in 0..8 {
        let w = entry(peer(3), key, MIB, 1);
        assert_eq!(offer(&mut s, &None, w), Merged::Changed);
    }
    let over = entry(peer(3), 8, 300, 1);
    assert_eq!(offer(&mut s, &None, over), Merged::Refused);
}

#[test]
fn an_author_that_becomes_known_leaves_the_reserve() {
    let mut s = state();
    let full = entry(peer(3), 0, MAX_STRANGER_BYTES, 1);
    assert_eq!(offer(&mut s, &known(&[2]), full), Merged::Changed);
    let other = entry(peer(4), 0, 300, 1);
    assert_eq!(offer(&mut s, &known(&[2]), other.clone()), Merged::Refused);
    let after = known(&[2, 3]);
    assert_eq!(
        offer(&mut s, &after, entry(peer(3), 1, 300, 1)),
        Merged::Changed
    );
    assert_eq!(offer(&mut s, &after, other), Merged::Changed);
}

#[test]
fn cost_after_replacements_matches_a_recount() {
    let mut s = state();
    for (key, cost, ts) in [
        (0, 900, 1),
        (1, 400, 1),
        (0, 300, 2),
        (1, 700, 2),
        (0, 999, 1),
    ] {
        s.merge(entry(peer(2), key, cost, ts));
    }
    let fresh: usize = s.entries().iter().map(cost).sum();
    assert_eq!(fresh, 1000);
    assert_eq!(s.cost_of(peer(2)), fresh);
}

/// The smallest entry of the stranger number `n`.
fn stranger(n: usize) -> WireEntry {
    let mut w = removal(peer(3), 0, 1);
    w.author[..8].copy_from_slice(&n.to_be_bytes());
    w
}

#[test]
fn two_sessions_into_one_state_share_the_reserve() {
    let (mut s, who) = (state(), known(&[2]));
    let (mut one, mut two) = (s.intake(who.clone()), s.intake(who));
    let mut changed = 0;
    for n in 0..MAX_STRANGERS * 2 {
        let intake = if n % 2 == 0 { &mut one } else { &mut two };
        changed += usize::from(s.merge_limited(stranger(n), intake) == Merged::Changed);
    }
    assert_eq!(changed, MAX_STRANGERS);
}

#[test]
fn a_known_author_does_not_refresh_a_stale_count() {
    let (mut s, who) = (state(), known(&[2]));
    let (mut one, mut two) = (s.intake(who.clone()), s.intake(who));
    assert_eq!(s.merge_limited(stranger(0), &mut one), Merged::Changed);
    for n in 1..MAX_STRANGERS {
        assert_eq!(s.merge_limited(stranger(n), &mut two), Merged::Changed);
    }
    let listed = removal(peer(2), 0, 1);
    assert_eq!(s.merge_limited(listed, &mut one), Merged::Changed);
    let over = stranger(MAX_STRANGERS);
    assert_eq!(s.merge_limited(over, &mut one), Merged::Refused);
}

#[test]
fn a_replacement_that_does_not_grow_enters_over_the_limits() {
    let (mut s, who) = (state(), known(&[2]));
    // The file has no limits: node 2 and the strangers together are over them.
    for key in 0..9 {
        s.merge(entry(peer(2), key, MIB, 1));
    }
    for n in 0..MAX_STRANGERS + 1 {
        s.merge(stranger(n));
    }
    let newer = |w: WireEntry| WireEntry { ts_micros: 2, ..w };
    let same = newer(entry(peer(2), 0, MIB, 1));
    assert_eq!(offer(&mut s, &who, same), Merged::Changed);
    assert_eq!(offer(&mut s, &who, removal(peer(2), 1, 2)), Merged::Changed);
    assert_eq!(offer(&mut s, &who, newer(stranger(0))), Merged::Changed);
}

/// Node 2 is known, and the node still learns the list.
fn learning() -> Known {
    Some(Arc::new(Authors {
        ids: [*peer(2).as_bytes()].into(),
        learning: true,
    }))
}

#[test]
fn a_node_that_learns_the_list_has_a_byte_limit() {
    let (mut s, who) = (state(), learning());
    for n in [3, 4] {
        let full = entry(peer(n), 0, MAX_AUTHOR_BYTES, 1);
        assert_eq!(offer(&mut s, &who, full), Merged::Changed);
    }
    let over = removal(peer(5), 0, 1);
    assert_eq!(offer(&mut s, &who, over), Merged::Refused);
}

#[test]
fn a_node_that_learns_the_list_has_a_large_reserve() {
    let mut s = state();
    let mut intake = s.intake(learning());
    for n in 0..NEW_NODE_STRANGERS {
        assert_eq!(s.merge_limited(stranger(n), &mut intake), Merged::Changed);
    }
    let over = stranger(NEW_NODE_STRANGERS);
    assert_eq!(s.merge_limited(over, &mut intake), Merged::Refused);
}
