//! Scenes of the freezes of nodes that get the role again and lose it again, of the own parts that
//! count, and of a freeze that breaks off between its parts.

use bytes::Bytes;

use super::freeze_scene_tests::{decides_now, regranted, roster_now};
use super::freeze_tests::{frozen, spied};
use super::support::*;
use crate::clock::unix_micros;
use crate::members::access::actions::{ActionRefusal, MemberAction};
use crate::members::access::freeze::freeze_key;
use crate::members::access::record::{exclude_key, revoke_key, AclKind, RECORD_TIME_END_MICROS};
use crate::members::access::write_spy::Write;
use crate::transport::net::contract::pid;
use crate::transport::net::{PeerId, ReplicaEntry};

#[tokio::test]
async fn a_freeze_of_a_node_that_lost_the_role_again_is_withdrawn() {
    // given: A got the role back, excluded the member and lost the role to B
    let world = regranted().await;
    let (a, b) = (other_admin(), pid(5));
    given_micros(&world, unix_micros(), b, AclKind::Revoke, a);
    world.refresh().await;
    assert!(!world.ledger().is_admin(&a));
    // when
    let act = MemberAction::Exclude(b, None);
    assert_eq!(world.apply(act).await, Ok(true));
    // then
    assert!(!world.ledger().is_member(&member()));
    assert_eq!(world.live_of(world.me, &freeze_key(&a, 0)).await, None);
    let third = freeze_key(&pid(6), 0);
    assert!(world.live_of(world.me, &third).await.is_some());
}

#[tokio::test]
async fn a_removal_after_a_return_is_frozen_with_records_dated_ahead() {
    // given: Z dated the admission and the role of A far ahead
    let world = setup(Seat::Root);
    let (a, z) = (other_admin(), pid(5));
    world.given_administrator(a);
    world.given_administrator(z);
    let ahead = RECORD_TIME_END_MICROS - 1;
    given_micros(&world, ahead, z, AclKind::Admit, a);
    given_micros(&world, ahead, z, AclKind::Grant, a);
    // when: A is excluded, comes back and loses the role
    let acts = [
        MemberAction::Exclude(a, None),
        MemberAction::Unexclude(a),
        MemberAction::Revoke(a),
    ];
    for act in acts {
        assert_eq!(world.apply(act).await, Ok(true));
    }
    // then
    assert!(world.ledger().standing.frozen.contains_key(&a));
    let before = roster_now(&world).await;
    decides_now(&world);
    assert_eq!(roster_now(&world).await, before);
}

#[tokio::test]
async fn excluding_a_frozen_node_withdraws_the_idle_freezes() {
    // given: B gave E the role; B and A lost it; E gave it back to A, and A excluded the member
    let mut world = setup(Seat::Root);
    let (a, b, e) = (other_admin(), pid(5), pid(6));
    world.given_administrator(a);
    world.given_administrator(b);
    world.given_admit(1, world.root, e);
    world.given_grant(3, b, e);
    for node in [b, a] {
        let act = MemberAction::Revoke(node);
        assert_eq!(world.apply(act).await, Ok(true));
    }
    given_micros(&world, unix_micros(), e, AclKind::Grant, a);
    given_micros(&world, unix_micros(), a, AclKind::Exclude, member());
    world.refresh().await;
    assert!(!world.ledger().is_member(&member()));
    let of_b = world.live_of(world.me, &freeze_key(&b, 0)).await;
    let spy = spied(&mut world);
    // when
    let act = MemberAction::Exclude(b, None);
    assert_eq!(world.apply(act).await, Ok(true));
    // then: the idle freeze of A goes first; A loses the role again, so a new one follows
    assert!(!world.ledger().is_member(&member()));
    let key = freeze_key(&a, 0);
    let of_a: Vec<Write> = spy
        .writes()
        .into_iter()
        .filter(|(_, k)| *k == key)
        .map(|(kind, _)| kind)
        .collect();
    assert_eq!(of_a, [Write::Del, Write::Set]);
    assert_eq!(world.live_of(world.me, &freeze_key(&b, 0)).await, of_b);
}

/// The entry of part `part` about the member by `author`; an empty value is a withdrawal.
fn part_entry(author: PeerId, part: u8, value: &'static [u8]) -> ReplicaEntry {
    ReplicaEntry {
        author,
        key: freeze_key(&member(), part),
        value: Bytes::from_static(value),
        ts_micros: 5_000_000,
    }
}

#[tokio::test]
async fn only_a_live_own_first_part_counts() {
    let me = setup(Seat::Root).me;
    let other = [
        part_entry(pid(5), 0, b"x"),
        part_entry(me, 0, b""),
        part_entry(me, 1, b"x"),
    ];
    for entry in other {
        // given
        let mut world = setup(Seat::Root);
        world.shared.put_raw(entry.clone());
        let spy = spied(&mut world);
        // when
        let act = MemberAction::Exclude(member(), None);
        assert_eq!(world.apply(act).await, Ok(true));
        // then
        let removal = (Write::SetAfter, exclude_key(&member()));
        assert_eq!(spy.writes(), [removal], "{entry:?}");
    }
}

#[tokio::test]
async fn a_freeze_broken_between_its_parts_stops_the_removal() {
    // given: an administrator with more decisions than one part holds
    let mut world = setup(Seat::Root);
    let a = other_admin();
    world.given_administrator(a);
    (20..111).for_each(|n| world.given_admit(10, a, pid(n)));
    let before = roster_now(&world).await;
    let spy = spied(&mut world);
    spy.refuse(&freeze_key(&a, 0));
    // when
    let result = world.apply(MemberAction::Revoke(a)).await;
    // then
    assert!(matches!(result, Err(ActionRefusal::Write(_))), "{result:?}");
    assert_eq!(world.live_of(world.me, &revoke_key(&a)).await, None);
    assert_eq!(roster_now(&world).await, before);
    // and when
    spy.allow();
    assert_eq!(world.apply(MemberAction::Revoke(a)).await, Ok(true));
    // then
    let parts = [freeze_key(&a, 1), freeze_key(&a, 1), freeze_key(&a, 0)];
    assert_eq!(spy.keys()[..3], parts);
    assert_eq!(frozen(&world, a).items.len(), 91);
}
