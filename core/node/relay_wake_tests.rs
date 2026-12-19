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

// --- helpers ---

async fn settle() {
    tokio::time::sleep(Duration::from_millis(100)).await;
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
