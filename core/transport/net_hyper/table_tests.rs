//! Session table: routing an incoming stream to its session.

use super::*;
use crate::transport::net::id::NodeSecret;
use crate::transport::net::stream::StreamPair;
use crate::transport::net_hyper::idle_peers::tests::Recorder;
use crate::transport::net_hyper::wire::{REFUSE_NO_SESSION, REFUSE_SESSION_CLOSED};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::duplex;
use tokio::sync::{mpsc, watch};

fn peer(n: u8) -> PeerId {
    NodeSecret::from_bytes(&[n; 32]).peer_id()
}

fn key(peer: PeerId, session: u64, numbered_by_us: bool) -> SessionKey {
    SessionKey {
        peer,
        session,
        numbered_by_us,
    }
}

fn pair() -> StreamPair {
    let (a, _b) = duplex(64);
    let (r, w) = tokio::io::split(a);
    StreamPair {
        send: Box::new(w),
        recv: Box::new(r),
    }
}

/// A helper in place of the removed `Sessions::route`: a queue slot, then sending the stream.
fn route(table: &Sessions, key: SessionKey, pair: StreamPair) -> Result<(), u32> {
    let permit = table.reserve(key)?;
    permit.send(pair);
    Ok(())
}

#[tokio::test]
async fn route_reaches_the_inserted_session() {
    let table = Sessions::new();
    let (tx, mut rx) = mpsc::channel(4);
    table.insert(key(peer(1), 7, true), tx);
    assert_eq!(route(&table, key(peer(1), 7, true), pair()), Ok(()));
    assert!(rx.recv().await.is_some());
}

#[test]
fn route_to_unknown_session_gives_no_session() {
    let table = Sessions::new();
    assert_eq!(
        route(&table, key(peer(1), 7, true), pair()),
        Err(REFUSE_NO_SESSION)
    );
}

#[test]
fn same_number_from_another_peer_does_not_match() {
    let table = Sessions::new();
    let (tx, _rx) = mpsc::channel(4);
    table.insert(key(peer(1), 7, true), tx);
    assert_eq!(
        route(&table, key(peer(2), 7, true), pair()),
        Err(REFUSE_NO_SESSION)
    );
    assert_eq!(
        route(&table, key(peer(1), 7, false), pair()),
        Err(REFUSE_NO_SESSION)
    );
}

#[test]
fn route_after_receiver_dropped_gives_closed_and_forgets() {
    let table = Sessions::new();
    let (tx, rx) = mpsc::channel(4);
    table.insert(key(peer(1), 7, true), tx);
    drop(rx);
    assert_eq!(
        route(&table, key(peer(1), 7, true), pair()),
        Err(REFUSE_SESSION_CLOSED)
    );
    assert_eq!(
        route(&table, key(peer(1), 7, true), pair()),
        Err(REFUSE_NO_SESSION)
    );
}

#[test]
fn remove_forgets_the_session() {
    let table = Sessions::new();
    let (tx, _rx) = mpsc::channel(4);
    table.insert(key(peer(1), 7, true), tx);
    table.remove(key(peer(1), 7, true));
    assert_eq!(
        route(&table, key(peer(1), 7, true), pair()),
        Err(REFUSE_NO_SESSION)
    );
}

#[tokio::test]
async fn close_all_empties_the_table() {
    let table = Sessions::new();
    let (tx, mut rx) = mpsc::channel(4);
    table.insert(key(peer(1), 7, true), tx);
    table.close_all();
    assert_eq!(
        route(&table, key(peer(1), 7, true), pair()),
        Err(REFUSE_NO_SESSION)
    );
    assert!(rx.recv().await.is_none(), "the sender must be dropped");
}

#[tokio::test]
async fn reserved_place_delivers_the_stream_later() {
    let table = Sessions::new();
    let (tx, mut rx) = mpsc::channel(4);
    table.insert(key(peer(1), 7, true), tx);
    let permit = table.reserve(key(peer(1), 7, true)).expect("slot is taken");
    permit.send(pair());
    assert!(rx.recv().await.is_some());
}

#[test]
fn reserve_for_unknown_or_dropped_session_gives_a_code() {
    let table = Sessions::new();
    assert_eq!(
        table.reserve(key(peer(1), 7, true)).err(),
        Some(REFUSE_NO_SESSION)
    );
    let (tx, rx) = mpsc::channel(4);
    table.insert(key(peer(1), 7, true), tx);
    drop(rx);
    assert_eq!(
        table.reserve(key(peer(1), 7, true)).err(),
        Some(REFUSE_SESSION_CLOSED)
    );
    assert_eq!(
        table.reserve(key(peer(1), 7, true)).err(),
        Some(REFUSE_NO_SESSION)
    );
}

#[test]
fn idle_aware_wakes_only_on_change() {
    let table = Sessions::new();
    let mut aware = table.idle_aware();
    let mut woke = |table_set: bool| {
        table.set_idle_aware(peer(1), table_set);
        let woke = aware.has_changed().unwrap();
        aware.mark_unchanged();
        woke
    };
    assert!(!woke(false));
    assert!(woke(true));
    assert!(!woke(true));
    assert!(woke(false));
}

#[test]
fn idle_aware_is_per_peer() {
    let table = Sessions::new();
    table.set_idle_aware(peer(1), true);
    table.set_idle_aware(peer(2), true);
    table.set_idle_aware(peer(1), false);
    let aware = table.idle_aware();
    assert!(!aware.borrow().contains(&peer(1)));
    assert!(aware.borrow().contains(&peer(2)));
}

fn table_with_library() -> (Sessions, Arc<Recorder>) {
    let library = Arc::new(Recorder::default());
    (Sessions::with_limits(library.clone()), library)
}

#[test]
fn remove_of_an_idle_session_clears_the_limit() {
    let (table, library) = table_with_library();
    table.set_peer_idle(key(peer(1), 7, true), true);
    table.remove(key(peer(1), 7, true));
    let long = Some(Duration::from_secs(75));
    assert_eq!(library.limits(), [long, None]);
}

#[test]
fn close_all_clears_the_limits() {
    let (table, library) = table_with_library();
    table.set_peer_idle(key(peer(1), 7, true), true);
    table.set_peer_idle(key(peer(2), 7, true), true);
    table.close_all();
    assert_eq!(library.limits()[2..], [None, None]);
}

#[test]
fn a_sleeper_mark_reaches_the_library_and_the_readers_until_close_all() {
    let library = Arc::new(Recorder::default());
    let table = Sessions::with_limits(library.clone());
    let peer = NodeSecret::from_bytes(&[9; 32]).peer_id();
    let marks = table.sleepers();
    table.set_sleeper(peer, true);
    assert!(marks.borrow().contains_key(&peer));
    table.close_all();
    assert!(marks.borrow().is_empty());
    let long = Some(crate::transport::net::idle::IDLE_DEAD_AFTER);
    assert_eq!(library.calls(), [(peer, long), (peer, None)]);
    table.set_sleeper(peer, true);
    table.set_sleeper(peer, false);
    assert!(marks.borrow().is_empty());
}

#[test]
fn only_the_node_itself_gets_a_handshake_signal() {
    let table = Sessions::new();
    let [one, two] = [1u8, 2].map(|n| NodeSecret::from_bytes(&[n; 32]).peer_id());
    let mut marks = table.sleepers();
    table.set_sleeper(one, true);
    table.set_sleeper(two, true);
    let of =
        |marks: &watch::Receiver<HashMap<PeerId, u64>>, peer| marks.borrow().get(&peer).copied();
    let (first, other) = (of(&marks, one), of(&marks, two));
    table.set_sleeper(one, true);
    assert_ne!(of(&marks, one), first);
    assert_eq!(of(&marks, two), other);
    marks.borrow_and_update();
    table.set_sleeper(one, false);
    assert_eq!(marks.borrow_and_update().get(&one), None);
    table.set_sleeper(one, false);
    assert!(
        !marks.has_changed().unwrap(),
        "a second removal woke the readers"
    );
}
