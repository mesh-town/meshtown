//! A node that gets its own admission or grant written again keeps the removals that it made
//! through the older record.

use std::sync::Arc;
use std::time::Instant;

use bytes::Bytes;

use super::confirm_tests::pass;
use super::freeze_scene_tests::{roster_now, take_back};
use super::freeze_tests::spied;
use super::support::*;
use crate::members::access::actions::{ActionRefusal, MemberAction};
use crate::members::access::freeze::freeze_key;
use crate::members::access::freeze_confirm::{Waits, SETTLE};
use crate::members::access::record::{admit_key, encode, exclude_key, key_for};
use crate::members::access::record::{AclKind, AclValue, Via, RECORD_TIME_END_MICROS};
use crate::members::access::tally::Exclusion;
use crate::members::access::write_spy::{Write, WriteSpy};
use crate::transport::net::contract::pid;
use crate::transport::net::{PeerId, ReplicaEntry};

const SECOND: u64 = 1_000_000;

/// The former admin of the scene.
fn former() -> PeerId {
    other_admin()
}

/// An exclusion with a note, at second `at`.
fn given_noted_exclude(world: &World, at: u64, author: PeerId, subject: PeerId) {
    let value = AclValue {
        kind: AclKind::Exclude,
        subject,
        via: Via::None,
        made_unix: at,
        note: "spam".to_owned(),
    };
    world.shared.put_raw(ReplicaEntry {
        author,
        key: exclude_key(&subject),
        value: Bytes::from(encode(&value)),
        ts_micros: at * SECOND,
    });
}

/// The former admin, admitted and granted by `me`, excluded the member at second 5.
fn removed_by_the_former_admin(seat: Seat) -> World {
    let world = setup(seat);
    world.given_admit(3, world.me, former());
    world.given_grant(4, world.me, former());
    given_noted_exclude(&world, 5, former(), member());
    world
}

/// The member stays excluded, by `me`, with the old time and note.
fn assert_kept(world: &World) {
    let ledger = world.ledger();
    let want = Exclusion {
        reason: Some("spam".to_owned()),
        ..Exclusion::removed(world.me, 5 * SECOND)
    };
    assert!(!ledger.is_member(&member()));
    assert_eq!(ledger.excluded.get(&member()), Some(&want));
}

async fn act(world: &World, act: MemberAction) {
    assert_eq!(world.apply(act).await, Ok(true));
}

async fn remove_and_return(world: &World) {
    act(world, MemberAction::Exclude(former(), None)).await;
    act(world, MemberAction::Admit(former())).await;
}

/// Another admin takes the role of the former admin at second 6.
fn given_role_taken(world: &World) {
    world.given_administrator(pid(5));
    world.given_record(6, pid(5), AclKind::Revoke, former());
}

#[tokio::test]
async fn a_return_keeps_out_the_nodes_the_former_admin_removed() {
    let world = removed_by_the_former_admin(Seat::Root);
    remove_and_return(&world).await;
    assert_kept(&world);
    assert!(world.ledger().is_member(&former()));
    assert!(!world.ledger().is_admin(&former()));
}

#[tokio::test]
async fn a_new_grant_over_the_old_one_keeps_them_out() {
    let world = removed_by_the_former_admin(Seat::Root);
    given_role_taken(&world);
    act(&world, MemberAction::Grant(former())).await;
    assert!(world.ledger().is_admin(&former()));
    assert_kept(&world);
}

#[tokio::test]
async fn a_return_and_a_new_grant_keep_them_out() {
    let world = removed_by_the_former_admin(Seat::Root);
    remove_and_return(&world).await;
    act(&world, MemberAction::Grant(former())).await;
    assert!(world.ledger().is_admin(&former()));
    assert_kept(&world);
}

#[tokio::test]
async fn a_new_grant_keeps_the_roles_that_the_former_admin_took() {
    // given: the former admin took the role of Q and then lost its own
    let world = removed_by_the_former_admin(Seat::Root);
    let q = pid(6);
    world.given_administrator(q);
    world.given_record(5, former(), AclKind::Revoke, q);
    given_role_taken(&world);
    // when
    act(&world, MemberAction::Grant(former())).await;
    // then
    let ledger = world.ledger();
    assert!(ledger.is_member(&q) && !ledger.is_admin(&q));
    assert_eq!(ledger.standing.lost.get(&q), Some(&(world.me, 5 * SECOND)));
}

#[tokio::test]
async fn a_removal_by_a_node_that_the_former_admin_promoted_stands() {
    let world = setup(Seat::Root);
    let g = pid(5);
    world.given_administrator(former());
    world.given_admit(1, world.me, g);
    world.given_grant(3, former(), g);
    world.given_exclude(4, g, member());
    remove_and_return(&world).await;
    assert!(!world.ledger().is_member(&member()));
}

#[tokio::test]
async fn another_admin_keeps_them_out_too() {
    let world = removed_by_the_former_admin(Seat::Admin);
    remove_and_return(&world).await;
    assert_kept(&world);
}

#[tokio::test]
async fn the_old_time_keeps_later_records_of_the_removed_admin_void() {
    // given: Z wrote an exclusion after the former admin removed it
    let world = setup(Seat::Root);
    let (z, w) = (pid(5), member());
    world.given_administrator(former());
    world.given_administrator(z);
    world.given_exclude(3, former(), z);
    world.given_exclude(4, z, w);
    // when
    remove_and_return(&world).await;
    // then
    assert!(!world.ledger().is_member(&z));
    assert!(world.ledger().is_member(&w));
}

/// The pass of the creator, twice, with the wait between them over.
async fn creator_passes(world: &World) {
    let (mut waits, mut now) = (Waits::default(), Instant::now());
    pass(world, &mut waits, now).await.unwrap();
    waits.note_sync(pid(200));
    now += SETTLE;
    pass(world, &mut waits, now).await.unwrap();
    world.refresh().await;
}

fn position(spy: &Arc<WriteSpy>, key: &[u8]) -> Option<usize> {
    spy.keys().iter().position(|k| k == key)
}

#[tokio::test]
async fn the_freeze_of_a_removed_admin_gets_the_new_author() {
    // given: Z excluded the member, the former admin removed Z, and the creator froze Z
    let mut world = setup(Seat::Root);
    let z = pid(5);
    world.given_administrator(former());
    world.given_administrator(z);
    world.given_exclude(3, z, member());
    world.given_exclude(4, former(), z);
    creator_passes(&world).await;
    assert_eq!(world.ledger().standing.frozen[&z].by, former());
    let spy = spied(&mut world);
    // when
    remove_and_return(&world).await;
    // then
    assert_eq!(world.ledger().standing.frozen[&z].by, world.me);
    let moved = position(&spy, &freeze_key(&z, 0)).expect("the freeze of Z is written");
    let admitted = position(&spy, &admit_key(&former())).expect("the admission is written");
    assert!(moved < admitted);
    let before = roster_now(&world).await;
    take_back(&world, z, exclude_key(&member()));
    assert_eq!(roster_now(&world).await, before);
    assert!(!world.ledger().is_member(&member()));
}

/// A tombstone of the own exclusion of the member.
fn given_own_takeback(world: &World, ts_micros: u64) {
    world.shared.put_raw(ReplicaEntry {
        author: world.me,
        key: exclude_key(&member()),
        value: Bytes::new(),
        ts_micros,
    });
}

#[tokio::test]
async fn an_own_later_takeback_does_not_stop_the_copy() {
    let world = removed_by_the_former_admin(Seat::Root);
    given_own_takeback(&world, 6 * SECOND);
    remove_and_return(&world).await;
    assert!(!world.ledger().is_member(&member()));
    assert_eq!(world.ledger().excluded[&member()].by, world.me);
}

#[tokio::test]
async fn the_first_admission_writes_no_copies() {
    let mut world = setup(Seat::Admin);
    world.given_exclude(3, world.root, member());
    let spy = spied(&mut world);
    act(&world, MemberAction::Admit(member())).await;
    let admission = key_for(AclKind::Admit, &member());
    assert_eq!(spy.writes(), [(Write::SetAfter, admission)]);
}

#[tokio::test]
async fn a_return_without_removals_writes_only_the_admission() {
    let mut world = setup(Seat::Root);
    act(&world, MemberAction::Exclude(member(), None)).await;
    let spy = spied(&mut world);
    act(&world, MemberAction::Admit(member())).await;
    assert_eq!(spy.writes(), [(Write::SetAfter, admit_key(&member()))]);
}

#[tokio::test]
async fn a_failed_copy_stops_the_return() {
    // given: the write of the copy fails
    let mut world = removed_by_the_former_admin(Seat::Root);
    act(&world, MemberAction::Exclude(former(), None)).await;
    let spy = spied(&mut world);
    spy.refuse(&exclude_key(&member()));
    // when
    let result = world.apply(MemberAction::Admit(former())).await;
    // then
    assert!(matches!(result, Err(ActionRefusal::Write(_))), "{result:?}");
    world.refresh().await;
    assert!(!world.ledger().is_member(&former()));
    assert!(!world.ledger().is_member(&member()));
    spy.allow();
    act(&world, MemberAction::Admit(former())).await;
    assert_kept(&world);
}

#[tokio::test]
async fn a_removal_that_cannot_be_kept_stops_the_return() {
    // given: the own record under the key of the copy is at the end of record time
    let world = removed_by_the_former_admin(Seat::Root);
    act(&world, MemberAction::Exclude(former(), None)).await;
    given_own_takeback(&world, RECORD_TIME_END_MICROS - 1);
    // when
    let result = world.apply(MemberAction::Admit(former())).await;
    // then
    assert_eq!(result, Err(ActionRefusal::NoEffect));
    world.refresh().await;
    assert!(!world.ledger().is_member(&former()));
    assert!(!world.ledger().is_member(&member()));
}
