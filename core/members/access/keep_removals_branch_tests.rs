//! One scene for each rule of the plan: which time a copy gets, which records are written and in
//! which order, and when nothing is written.

use std::sync::Arc;

use bytes::Bytes;

use super::confirm_tests::pass;
use super::freeze_scene_tests::roster_now;
use super::freeze_tests::spied;
use super::keep_removals_scene_tests::*;
use super::support::*;
use crate::members::access::actions::{ActionRefusal, MemberAction};
use crate::members::access::freeze::{encode_parts, freeze_key, Freeze};
use crate::members::access::freeze_confirm::{Waits, SETTLE};
use crate::members::access::keep_removals::keep_removals;
use crate::members::access::record::{exclude_key, key_for, AclKind, RECORD_TIME_END_MICROS};
use crate::members::access::write_spy::{Write, WriteSpy};
use crate::transport::net::contract::pid;
use crate::transport::net::{PeerId, ReplicaEntry};

const SECOND: u64 = 1_000_000;

fn z() -> PeerId {
    pid(6)
}

/// The creator `me`, the member, and the admins P, B and Z.
fn three_admins(seat: Seat) -> World {
    let world = setup(seat);
    for node in [other_admin(), second_admin(), z()] {
        world.given_administrator(node);
    }
    world
}

async fn grant_again(world: &World) {
    let act = MemberAction::Grant(other_admin());
    assert_eq!(world.apply(act).await, Ok(true));
}

fn keys(spy: &Arc<WriteSpy>) -> Vec<Vec<u8>> {
    spy.keys()
}

#[tokio::test]
async fn the_copy_has_the_time_of_the_removal_that_is_lost() {
    // given: P removed Z, B removed Z later, and Z wrote an exclusion between them
    let world = three_admins(Seat::Root);
    world.given_exclude(5, other_admin(), z());
    world.given_exclude(6, z(), member());
    world.given_exclude(8, second_admin(), z());
    // when
    remove_and_return(&world).await;
    // then
    let ledger = world.ledger();
    assert_eq!(ledger.excluded[&z()].at_micros, 5 * SECOND);
    assert!(ledger.is_member(&member()));
}

#[tokio::test]
async fn a_revocation_keeps_its_first_time_unless_an_own_one_is_later() {
    for (second, want) in [(None, 5), (Some(true), 8)] {
        let world = three_admins(Seat::Root);
        let author = second.map_or(second_admin(), |_| world.me);
        world.given_administrator(q());
        world.given_record(5, other_admin(), AclKind::Revoke, q());
        world.given_record(8, author, AclKind::Revoke, q());
        take_and_return_the_role(&world, 9).await;
        let lost = world.ledger().standing.lost.get(&q()).copied();
        assert_eq!(lost, Some((world.me, want * SECOND)), "{second:?}");
    }
}

#[tokio::test]
async fn an_excluded_admin_gets_one_copy_and_no_revocation() {
    let mut world = three_admins(Seat::Root);
    world.given_exclude(5, other_admin(), z());
    let spy = spied(&mut world);
    remove_and_return(&world).await;
    let written = keys(&spy);
    let copies = written.iter().filter(|k| **k == exclude_key(&z()));
    assert_eq!(copies.count(), 1);
    assert!(!written.contains(&key_for(AclKind::Revoke, &z())));
    assert!(!world.ledger().is_member(&z()));
}

#[tokio::test]
async fn a_copy_is_not_earlier_than_the_own_role() {
    // given: `me` is not the creator and got the role again after P removed the member
    let world = setup(Seat::Admin);
    world.given_administrator(second_admin());
    world.given_admit(1, world.root, other_admin());
    world.given_exclude(5, other_admin(), member());
    world.given_record(3, world.me, AclKind::Grant, other_admin());
    world.given_record(9, second_admin(), AclKind::Revoke, world.me);
    world.given_record(10, second_admin(), AclKind::Grant, world.me);
    // when
    take_and_return_the_role(&world, 11).await;
    // then
    let ledger = world.ledger();
    assert_eq!(ledger.excluded[&member()].at_micros, 10 * SECOND);
}

/// The pass of the creator, twice, with the wait between them over.
async fn creator_passes(world: &World) {
    let (mut waits, mut now) = (Waits::default(), std::time::Instant::now());
    pass(world, &mut waits, now).await.unwrap();
    waits.note_sync(pid(200));
    now += SETTLE;
    pass(world, &mut waits, now).await.unwrap();
    world.refresh().await;
}

#[tokio::test]
async fn a_freeze_with_an_own_removal_as_its_cause_is_not_written_again() {
    let mut world = three_admins(Seat::Root);
    world.given_exclude(5, world.me, z());
    world.given_exclude(8, other_admin(), z());
    creator_passes(&world).await;
    let frozen = world.ledger().standing.frozen.get(&z()).cloned();
    assert_eq!(frozen.as_ref().map(|f| f.by), Some(world.me));
    let spy = spied(&mut world);
    remove_and_return(&world).await;
    assert!(!keys(&spy).contains(&freeze_key(&z(), 0)));
    assert_eq!(world.ledger().standing.frozen.get(&z()).cloned(), frozen);
}

/// A freeze of the creator: `by` took the role of Z at second 5.
fn given_freeze(world: &World, by: PeerId) {
    let freeze = Freeze {
        author: world.root,
        subject: z(),
        by,
        at_micros: 5 * SECOND,
        items: Vec::new(),
    };
    let parts = encode_parts(&freeze, |_| true).parts;
    for (part, value) in (0..).zip(parts) {
        world.shared.put_raw(ReplicaEntry {
            author: world.root,
            key: freeze_key(&z(), part),
            value: Bytes::from(value),
            ts_micros: 6 * SECOND,
        });
    }
}

#[tokio::test]
async fn only_the_creator_moves_a_freeze() {
    // given: `me` is not the creator and let P in, P removed Z, and the creator froze Z
    let mut world = setup(Seat::Admin);
    world.given_administrator(z());
    world.given_admit(3, world.me, other_admin());
    world.given_grant(4, world.me, other_admin());
    world.given_exclude(5, other_admin(), z());
    given_freeze(&world, other_admin());
    let spy = spied(&mut world);
    // when
    remove_and_return(&world).await;
    // then: the copy is written, the freeze is not
    assert!(keys(&spy).contains(&exclude_key(&z())));
    assert!(!keys(&spy).contains(&freeze_key(&z(), 0)));
    assert!(!world.ledger().is_member(&z()));
}

#[tokio::test]
async fn a_removal_before_a_revocation_of_the_next_hour_is_kept() {
    // given: the role of P ends in an hour, and P removed Z before that
    let world = three_admins(Seat::Root);
    let hour = in_an_hour() * SECOND;
    given_micros(&world, hour, second_admin(), AclKind::Revoke, other_admin());
    let half = hour - 1_800 * SECOND;
    given_micros(&world, half, other_admin(), AclKind::Exclude, z());
    // when
    grant_again(&world).await;
    // then
    assert!(!world.ledger().is_member(&z()));
}

#[tokio::test]
async fn a_list_that_copies_cannot_hold_gets_no_write() {
    // given: `me` granted P, P removed the member, and `me` lost the role
    let mut world = setup(Seat::Admin);
    world.given_admit(1, world.root, other_admin());
    world.given_grant(3, world.me, other_admin());
    world.given_record(4, world.root, AclKind::Revoke, world.me);
    world.given_exclude(5, other_admin(), member());
    let spy = spied(&mut world);
    // when
    let p = other_admin();
    let kept = keep_removals(&*spy, world.root, AclKind::Grant, p, 0).await;
    // then
    assert!(!kept.unwrap());
    assert_eq!(spy.writes(), Vec::<(Write, Vec<u8>)>::new());
}

#[tokio::test]
async fn a_return_is_not_refused_when_two_admins_took_the_role() {
    // given: P took the role of Q, `me` did it later, and Q admitted X between them
    let world = empty_world();
    let p = other_admin();
    for node in [p, second_admin(), q()] {
        world.given_administrator(node);
    }
    world.given_admit(1, world.me, x());
    world.given_exclude(4, world.me, x());
    world.given_record(5, p, AclKind::Revoke, q());
    given_micros(&world, 5 * SECOND + 500, q(), AclKind::Admit, x());
    world.given_record(6, world.me, AclKind::Revoke, q());
    // when
    take_and_return_the_role(&world, 7).await;
    // then
    assert!(!world.ledger().is_member(&x()));
}

#[tokio::test]
async fn a_plan_that_fails_writes_nothing() {
    // given: the own record under the key of the copy is at the end of record time
    let mut world = three_admins(Seat::Root);
    world.given_exclude(5, other_admin(), member());
    let act = MemberAction::Exclude(other_admin(), None);
    assert_eq!(world.apply(act).await, Ok(true));
    world.shared.put_raw(ReplicaEntry {
        author: world.me,
        key: exclude_key(&member()),
        value: Bytes::new(),
        ts_micros: RECORD_TIME_END_MICROS - 1,
    });
    let spy = spied(&mut world);
    // when
    let result = world.apply(MemberAction::Admit(other_admin())).await;
    // then
    assert_eq!(result, Err(ActionRefusal::NoEffect));
    assert_eq!(spy.writes(), Vec::<(Write, Vec<u8>)>::new());
}

#[tokio::test]
async fn the_removals_of_unwanted_nodes_go_first() {
    let mut world = own_revocation_under_the_copy();
    world.given_record(20, second_admin(), AclKind::Revoke, other_admin());
    let spy = spied(&mut world);
    grant_again(&world).await;
    let want = [
        (Write::SetAt, exclude_key(&x())),
        (Write::SetAt, key_for(AclKind::Revoke, &q())),
        (Write::SetAfter, key_for(AclKind::Grant, &other_admin())),
    ];
    assert_eq!(spy.writes(), want);
}

#[tokio::test]
async fn a_freeze_of_a_node_that_left_stays() {
    // given: `me` took the role of A, B gave it back, A admitted X and left
    let mut world = three_admins(Seat::Root);
    world.given_administrator(q());
    world.given_record(5, world.me, AclKind::Revoke, q());
    world.given_record(7, second_admin(), AclKind::Grant, q());
    world.given_admit(8, q(), x());
    world.given_leave(9, q());
    creator_passes(&world).await;
    let frozen = world.ledger().standing.frozen.get(&q()).cloned();
    assert_eq!(frozen.as_ref().map(|f| f.by), Some(world.me));
    let spy = spied(&mut world);
    // when: P returns, and A writes a late record with an old time
    remove_and_return(&world).await;
    let before = roster_now(&world).await;
    given_micros(&world, 8 * SECOND + 1, q(), AclKind::Exclude, member());
    // then
    assert!(!keys(&spy).contains(&freeze_key(&q(), 0)));
    assert_eq!(world.ledger().standing.frozen.get(&q()).cloned(), frozen);
    assert_eq!(roster_now(&world).await, before);
}
