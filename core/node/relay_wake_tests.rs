//! Tests of the relay watch: which adverts count as a new relay, and when the watch signals.

use super::*;
use crate::members::access::tally::Ledger;
use crate::members::access::view::{AccessView, Verdicts};
use crate::transport::net::contract::secret;
use crate::transport::net::mem::{MemReplica, MemSyncNet};
use crate::transport::net::sync_backend::{SyncCtx, REPLICA_NET};
use crate::transport::net::ReplicaEntry;
use std::collections::BTreeSet;
use std::time::Duration;

const ME: u8 = 1;
const MEMBER: u8 = 5;

#[test]
fn a_new_relay_key_is_reported() {
    // given
    let members = members_of(&[MEMBER]);
    let adverts = adverts(&[(MEMBER, key(7).to_vec())]);
    // when
    let got = new_relay_keys(&HashSet::new(), &adverts, &members, peer(ME));
    // then
    assert_eq!(got, vec![key(7)]);
}

#[test]
fn a_known_relay_key_is_not_reported() {
    // given: the key is already in the seen set
    let members = members_of(&[MEMBER]);
    let adverts = adverts(&[(MEMBER, key(7).to_vec())]);
    let seen = HashSet::from([key(7)]);
    // when
    let got = new_relay_keys(&seen, &adverts, &members, peer(ME));
    // then
    assert!(got.is_empty(), "got: {got:?}");
}

#[test]
fn own_advert_is_ignored() {
    // given: the advert is the own record
    let members = members_of(&[MEMBER, ME]);
    let adverts = adverts(&[(ME, key(7).to_vec())]);
    // when
    let got = new_relay_keys(&HashSet::new(), &adverts, &members, peer(ME));
    // then
    assert!(got.is_empty(), "got: {got:?}");
}

#[test]
fn advert_of_a_non_member_is_ignored() {
    // given: member 6 does not exist in the list
    let members = members_of(&[MEMBER]);
    let adverts = adverts(&[(6, key(7).to_vec())]);
    // when
    let got = new_relay_keys(&HashSet::new(), &adverts, &members, peer(ME));
    // then
    assert!(got.is_empty(), "got: {got:?}");
}

#[test]
fn short_value_is_ignored() {
    // given: 31 bytes are not an advert
    let members = members_of(&[MEMBER]);
    let adverts = adverts(&[(MEMBER, vec![7; 31])]);
    // when
    let got = new_relay_keys(&HashSet::new(), &adverts, &members, peer(ME));
    // then
    assert!(got.is_empty(), "got: {got:?}");
}

#[tokio::test]
async fn watch_signals_only_a_new_relay() {
    // given: the watch runs on an empty replica
    let replica = replica_of(ME);
    let (tx, rx) = watch::channel(0u64);
    let task = crate::node::output::spawn(watch_relay_adverts(
        replica.clone(),
        members_of(&[MEMBER]),
        peer(ME),
        tx,
    ));
    settle().await;
    // when: a member advertises a new relay
    replica.put_raw(entry(MEMBER, &key(7), 1_000));
    settle().await;
    // then: one signal
    assert_eq!(*rx.borrow(), 1);
    // when: the same relay key comes with another address
    let mut value = key(7).to_vec();
    value.extend_from_slice(&[203, 0, 113, 9, 0x0f, 0xa1]);
    replica.put_raw(entry(MEMBER, &value, 2_000));
    settle().await;
    // then: no new signal
    assert_eq!(*rx.borrow(), 1);
    task.abort();
}

#[tokio::test]
async fn startup_read_does_not_signal_a_relay_already_in_the_replica() {
    // given: a relay is in the replica before the watch starts
    let replica = replica_of(ME);
    replica.put_raw(entry(MEMBER, &key(7), 1_000));
    let (tx, rx) = watch::channel(0u64);
    let task = crate::node::output::spawn(watch_relay_adverts(
        replica.clone(),
        members_of(&[MEMBER, 6]),
        peer(ME),
        tx,
    ));
    settle().await;
    // when: the same relay key comes again with another address
    let mut value = key(7).to_vec();
    value.extend_from_slice(&[203, 0, 113, 9, 0x0f, 0xa1]);
    replica.put_raw(entry(MEMBER, &value, 2_000));
    settle().await;
    // then: no signal at all
    assert_eq!(*rx.borrow(), 0);
    // when: another member advertises a new relay key
    replica.put_raw(entry(6, &key(8), 3_000));
    settle().await;
    // then: one signal
    assert_eq!(*rx.borrow(), 1);
    task.abort();
}

#[test]
fn a_rewritten_advert_with_the_same_value_is_reported() {
    // given: the member has a live record
    let members = members_of(&[MEMBER]);
    let seen = HashSet::from([key(7)]);
    let last = adverts_at(&[(MEMBER, key(7).to_vec(), 1_000)]);
    // when: the same value comes with a newer time
    let now = adverts_at(&[(MEMBER, key(7).to_vec(), 2_000)]);
    // then
    assert!(relay_serves_again(&seen, &last, &now, &members, peer(ME)));
}

#[test]
fn the_same_entry_again_is_not_reported() {
    let members = members_of(&[MEMBER]);
    let seen = HashSet::from([key(7)]);
    let last = adverts_at(&[(MEMBER, key(7).to_vec(), 1_000)]);
    assert!(!relay_serves_again(&seen, &last, &last, &members, peer(ME)));
}

#[test]
fn an_advert_back_after_a_tombstone_is_reported() {
    // given: the last read had no live record of the member; the key is known
    let members = members_of(&[MEMBER]);
    let seen = HashSet::from([key(7)]);
    let mut value = key(7).to_vec();
    value.extend_from_slice(&[203, 0, 113, 9, 0x0f, 0xa1]);
    let now = adverts_at(&[(MEMBER, value, 3_000)]);
    // then
    assert!(relay_serves_again(
        &seen,
        &HashMap::new(),
        &now,
        &members,
        peer(ME)
    ));
}

#[test]
fn a_non_member_advert_is_remembered_without_a_signal() {
    // given: the author is not a member
    let advert = adverts_at(&[(6, key(7).to_vec(), 1_000)]);
    let mut seen = HashSet::new();
    let none = HashMap::new();
    assert!(!relay_serves_again(
        &seen,
        &none,
        &advert,
        &members_of(&[MEMBER]),
        peer(ME)
    ));
    seen.insert(key(7));
    // when: the author becomes a member, the record is the same
    let members = members_of(&[MEMBER, 6]);
    assert!(!relay_serves_again(
        &seen,
        &advert,
        &advert,
        &members,
        peer(ME)
    ));
    // when: the author writes the record again
    let newer = adverts_at(&[(6, key(7).to_vec(), 2_000)]);
    assert!(relay_serves_again(
        &seen,
        &advert,
        &newer,
        &members,
        peer(ME)
    ));
}

#[test]
fn a_new_key_with_a_live_record_before_is_reported() {
    // given: the member had a live record with another key
    let members = members_of(&[MEMBER]);
    let seen = HashSet::from([key(7)]);
    let last = adverts_at(&[(MEMBER, key(7).to_vec(), 1_000)]);
    // when: the key changes
    let now = adverts_at(&[(MEMBER, key(8).to_vec(), 2_000)]);
    // then
    assert!(relay_serves_again(&seen, &last, &now, &members, peer(ME)));
}

#[test]
fn the_own_advert_never_signals_a_rewrite() {
    let members = members_of(&[MEMBER, ME]);
    let seen = HashSet::from([key(7)]);
    let last = adverts_at(&[(ME, key(7).to_vec(), 1_000)]);
    let now = adverts_at(&[(ME, key(7).to_vec(), 2_000)]);
    assert!(!relay_serves_again(&seen, &last, &now, &members, peer(ME)));
    assert!(!relay_serves_again(
        &seen,
        &HashMap::new(),
        &now,
        &members,
        peer(ME)
    ));
}

#[test]
fn a_member_record_that_does_not_decode_is_not_reported() {
    // given: 31 bytes are not an advert
    let members = members_of(&[MEMBER]);
    let seen = HashSet::new();
    let now = adverts_at(&[(MEMBER, vec![7; 31], 1_000)]);
    // then: no signal for a new record
    assert!(!relay_serves_again(
        &seen,
        &HashMap::new(),
        &now,
        &members,
        peer(ME)
    ));
    // when: the same bad value comes again with a newer time
    let last = now;
    let newer = adverts_at(&[(MEMBER, vec![7; 31], 2_000)]);
    // then: still no signal
    assert!(!relay_serves_again(
        &seen,
        &last,
        &newer,
        &members,
        peer(ME)
    ));
}

#[tokio::test]
async fn learn_remembers_a_non_member_advert_without_a_signal() {
    // given: a record of an author that is not a member
    let replica = replica_of(ME);
    replica.put_raw(entry(6, &key(7), 1_000));
    let (mut seen, mut last) = (HashSet::new(), HashMap::new());
    let alone = members_of(&[MEMBER]);
    // then: no signal, but the key and the author are remembered
    assert!(!learn(&*replica, &alone, peer(ME), &mut seen, &mut last).await);
    assert!(seen.contains(&key(7)));
    assert!(last.contains_key(&peer(6)));
    // when: the author becomes a member, the record is the same
    let both = members_of(&[MEMBER, 6]);
    assert!(!learn(&*replica, &both, peer(ME), &mut seen, &mut last).await);
    // when: the author writes the record again
    replica.put_raw(entry(6, &key(7), 2_000));
    assert!(learn(&*replica, &both, peer(ME), &mut seen, &mut last).await);
}

#[tokio::test]
async fn watch_signals_a_relay_that_serves_again() {
    let replica = replica_of(ME);
    let (tx, rx) = watch::channel(0u64);
    let task = crate::node::output::spawn(watch_relay_adverts(
        replica.clone(),
        members_of(&[MEMBER]),
        peer(ME),
        tx,
    ));
    settle().await;
    replica.put_raw(entry(MEMBER, &key(7), 1_000));
    settle().await;
    assert_eq!(*rx.borrow(), 1);
    // when: the relay stops (tombstone)
    replica.put_raw(entry(MEMBER, &[], 2_000));
    settle().await;
    assert_eq!(*rx.borrow(), 1);
    // when: the relay serves again with the same record
    replica.put_raw(entry(MEMBER, &key(7), 3_000));
    settle().await;
    assert_eq!(*rx.borrow(), 2);
    // when: the same record repeats
    replica.put_raw(entry(MEMBER, &key(7), 3_000));
    settle().await;
    assert_eq!(*rx.borrow(), 2);
    task.abort();
}

// --- helpers ---

async fn settle() {
    tokio::time::sleep(Duration::from_millis(100)).await;
}

fn adverts_at(list: &[(u8, Vec<u8>, u64)]) -> HashMap<PeerId, Advert> {
    list.iter()
        .map(|(seed, value, ts)| (peer(*seed), (Bytes::from(value.clone()), *ts)))
        .collect()
}

fn adverts(list: &[(u8, Vec<u8>)]) -> HashMap<PeerId, Bytes> {
    list.iter()
        .map(|(seed, value)| (peer(*seed), Bytes::from(value.clone())))
        .collect()
}

/// Members admitted by the list and connected: `seeds`.
fn members_of(seeds: &[u8]) -> Members {
    let mut ledger = Ledger::empty();
    ledger.admitted = seeds.iter().map(|s| peer(*s)).chain([peer(ME)]).collect();
    let view = AccessView::open();
    view.publish(Verdicts {
        me: peer(ME),
        ledger: Arc::new(ledger),
        blocks: BTreeSet::new(),
    });
    let members = Members::with_access(view);
    for seed in seeds {
        members.add_verified_conn(peer(*seed));
    }
    members
}

fn peer(seed: u8) -> PeerId {
    secret(seed).peer_id()
}

fn key(seed: u8) -> [u8; 32] {
    [seed; 32]
}

fn replica_of(owner: u8) -> Arc<MemReplica> {
    let ctx = SyncCtx {
        secret: secret(owner),
        network_seed: [9; 32],
        store_dir: None,
    };
    MemSyncNet::new()
        .backend(ctx)
        .replica_mem(REPLICA_NET)
        .expect("replica")
}

fn entry(author: u8, value: &[u8], ts_micros: u64) -> ReplicaEntry {
    ReplicaEntry {
        author: peer(author),
        key: RELAY_ADVERT_KEY.to_vec(),
        value: Bytes::copy_from_slice(value),
        ts_micros,
    }
}
