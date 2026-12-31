//! The check of the list before an own revocation moves (`freeze_draft.rs`), and the time of that
//! revocation when the loss is dated ahead.

use std::time::Instant;

use bytes::Bytes;

use super::confirm_tests::{pass, settle};
use super::forgery_tests::apply;
use super::freeze_scene_tests::roster_now;
use super::freeze_tests::{frozen, spied};
use super::support::*;
use crate::clock::unix_micros;
use crate::members::access::actions::MemberAction;
use crate::members::access::freeze::{freeze_key, Freeze, FREEZE_PREFIX};
use crate::members::access::freeze_confirm::{Waits, SETTLE};
use crate::members::access::freeze_write::write_freeze;
use crate::members::access::record::{revoke_key, AclKind, RECORD_TIME_END_MICROS};
use crate::transport::net::contract::pid;
use crate::transport::net::{PeerId, ReplicaEntry};

const SECOND: u64 = 1_000_000;
const HALF_AN_HOUR: u64 = 1_800 * SECOND;

/// The administrators `a` and `b` and the member `x`.
fn two_admins() -> (World, PeerId, PeerId) {
    let world = setup(Seat::Root);
    let (a, b) = (other_admin(), pid(5));
    world.given_administrator(a);
    world.given_administrator(b);
    world.given_admit(1, world.root, outsider());
    (world, a, b)
}

/// The creator took the role of `a` at second 10, `b` gave it back at 15.
fn taken_twice(last: impl Fn(&World, PeerId)) -> (World, PeerId, PeerId) {
    let (world, a, b) = two_admins();
    world.given_record(10, world.me, AclKind::Revoke, a);
    last(&world, a);
    world.given_grant(15, b, a);
    (world, a, b)
}

/// `a` removed `x` at second 12, without the role; `b` took the role again at 20.
fn with_a_void_removal() -> (World, PeerId, PeerId) {
    let (world, a, b) = taken_twice(|w, a| w.given_exclude(12, a, outsider()));
    world.given_record(20, b, AclKind::Revoke, a);
    (world, a, b)
}

async fn keeps_the_revocation_of_second_ten(mut world: World, a: PeerId, b: PeerId) {
    let before = roster_now(&world).await;
    settle(&world).await;
    assert_eq!(roster_now(&world).await, before);
    assert_eq!(frozen(&world, a).by, b);
    assert_eq!(world.live_ts(&revoke_key(&a)).await, Some(10 * SECOND));
    let spy = spied(&mut world);
    settle(&world).await;
    assert_eq!(spy.writes(), []);
}

#[tokio::test]
async fn a_moved_own_revocation_does_not_bring_void_decisions_back() {
    let (world, a, b) = with_a_void_removal();
    world.refresh().await;
    assert!(world.ledger().is_member(&outsider()));
    keeps_the_revocation_of_second_ten(world, a, b).await;
}

#[tokio::test]
async fn a_moved_own_revocation_does_not_bring_a_void_grant_back() {
    let (world, a, b) = taken_twice(|w, a| w.given_grant(12, a, outsider()));
    world.given_record(20, b, AclKind::Revoke, a);
    keeps_the_revocation_of_second_ten(world, a, b).await;
}

#[tokio::test]
async fn an_earlier_own_revocation_moves_when_the_list_stays() {
    let (world, a, b) = taken_twice(|_, _| ());
    world.given_record(20, b, AclKind::Revoke, a);
    settle(&world).await;
    assert_eq!(frozen(&world, a).by, world.me);
    assert_eq!(world.live_ts(&revoke_key(&a)).await, Some(20 * SECOND));
}

#[tokio::test]
async fn a_role_given_up_moves_the_own_revocation_without_a_check() {
    let (world, a, _) = taken_twice(|w, a| w.given_exclude(12, a, outsider()));
    world.given_record(20, a, AclKind::Revoke, a);
    settle(&world).await;
    assert_eq!(frozen(&world, a).by, world.me);
    assert!(!world.ledger().is_member(&outsider()));
}

#[tokio::test]
async fn the_creator_removes_a_node_whose_own_revocation_cannot_move() {
    let (world, a, _) = with_a_void_removal();
    apply(&world, MemberAction::Exclude(a, None)).await;
    assert!(world.ledger().is_member(&outsider()));
    apply(&world, MemberAction::Unexclude(a)).await;
    assert!(world.ledger().is_member(&outsider()));
    assert!(world.ledger().standing.frozen.contains_key(&a));
    assert!(!world.ledger().is_admin(&a));
}

/// `b` took the role of `a` with a time at the end of record time.
fn dated_ahead() -> (World, PeerId, PeerId) {
    let (world, a, b) = two_admins();
    given_micros(&world, RECORD_TIME_END_MICROS - 1, b, AclKind::Revoke, a);
    (world, a, b)
}

async fn own_time_of(world: &World, a: PeerId) -> u64 {
    world.live_ts(&revoke_key(&a)).await.expect("a revocation")
}

#[tokio::test]
async fn a_loss_dated_ahead_does_not_spoil_the_own_key() {
    let (mut world, a, b) = dated_ahead();
    let start = unix_micros();
    settle(&world).await;
    let at = own_time_of(&world, a).await;
    assert!(at >= start && at < start + 2 * HALF_AN_HOUR, "{at}");
    assert_eq!(frozen(&world, a).at_micros, at);
    let spy = spied(&mut world);
    settle(&world).await;
    assert_eq!(spy.writes(), []);
    apply(&world, MemberAction::Exclude(b, None)).await;
    apply(&world, MemberAction::Grant(a)).await;
    apply(&world, MemberAction::Revoke(a)).await;
}

#[tokio::test]
async fn a_loss_dated_ahead_keeps_the_decisions_of_the_node() {
    let (world, a, _) = dated_ahead();
    let decided = unix_micros() + HALF_AN_HOUR;
    given_micros(&world, decided, a, AclKind::Exclude, outsider());
    settle(&world).await;
    assert!(!world.ledger().is_member(&outsider()));
    assert!(own_time_of(&world, a).await > decided);
}

#[tokio::test]
async fn a_loss_dated_ahead_follows_a_grant_dated_ahead() {
    let (world, a, b) = two_admins();
    let c = pid(6);
    world.given_administrator(c);
    world.given_record(5, c, AclKind::Revoke, a);
    let granted = unix_micros() + HALF_AN_HOUR;
    given_micros(&world, granted, b, AclKind::Grant, a);
    given_micros(&world, RECORD_TIME_END_MICROS - 1, b, AclKind::Revoke, a);
    settle(&world).await;
    assert_eq!(own_time_of(&world, a).await, granted);
    assert_eq!(frozen(&world, a).by, world.me);
}

#[tokio::test]
async fn a_spoiled_own_key_keeps_the_other_cause() {
    let (mut world, a, b) = two_admins();
    world.shared.put_raw(ReplicaEntry {
        author: world.me,
        key: revoke_key(&a),
        value: Bytes::new(),
        ts_micros: RECORD_TIME_END_MICROS - 1,
    });
    world.given_record(20, b, AclKind::Revoke, a);
    settle(&world).await;
    assert_eq!(frozen(&world, a).by, b);
    assert_eq!(world.live_ts(&revoke_key(&a)).await, None);
    let spy = spied(&mut world);
    settle(&world).await;
    assert_eq!(spy.writes(), []);
}

#[tokio::test]
async fn a_departure_does_not_bring_void_decisions_back() {
    let (world, a, _) = taken_twice(|w, a| w.given_exclude(12, a, outsider()));
    world.given_leave(20, a);
    world.refresh().await;
    assert!(world.ledger().is_member(&outsider()));
    keeps_the_revocation_of_second_ten(world, a, a).await;
}

#[tokio::test]
async fn a_grant_dated_ahead_does_not_spoil_the_own_key() {
    let (mut world, _, b) = two_admins();
    let x = outsider();
    given_micros(&world, RECORD_TIME_END_MICROS - 1, b, AclKind::Grant, x);
    given_micros(&world, RECORD_TIME_END_MICROS - 1, b, AclKind::Revoke, x);
    settle(&world).await;
    assert_eq!(world.live_of(world.me, &revoke_key(&x)).await, None);
    assert_eq!(frozen(&world, x).by, b);
    let spy = spied(&mut world);
    settle(&world).await;
    assert_eq!(spy.writes(), []);
    apply(&world, MemberAction::Exclude(b, None)).await;
    apply(&world, MemberAction::Grant(x)).await;
    apply(&world, MemberAction::Revoke(x)).await;
    apply(&world, MemberAction::Exclude(x, None)).await;
    apply(&world, MemberAction::Unexclude(x)).await;
}

#[tokio::test]
async fn a_role_given_up_after_a_grant_dated_ahead_is_frozen() {
    let (world, a, b) = two_admins();
    world.given_record(5, world.me, AclKind::Revoke, a);
    let granted = unix_micros() + 2 * 86_400 * SECOND;
    given_micros(&world, granted, b, AclKind::Grant, a);
    given_micros(&world, granted + SECOND, a, AclKind::Revoke, a);
    settle(&world).await;
    assert_eq!(frozen(&world, a).by, world.me);
}

#[tokio::test]
async fn a_failed_freeze_does_not_revive_an_idle_one() {
    let (mut world, a, b) = two_admins();
    world.given_record(10, world.me, AclKind::Revoke, a);
    world.refresh().await;
    let idle = Freeze {
        author: world.me,
        subject: a,
        by: world.me,
        at_micros: 10 * SECOND,
        items: Vec::new(),
    };
    write_freeze(&*world.shared, &idle, &world.ledger())
        .await
        .unwrap();
    world.given_grant(15, b, a);
    world.given_exclude(17, a, outsider());
    world.given_record(20, b, AclKind::Revoke, a);
    let spy = spied(&mut world);
    spy.refuse_values(FREEZE_PREFIX);
    let (mut waits, start) = (Waits::default(), Instant::now());
    pass(&world, &mut waits, start).await.unwrap();
    waits.note_sync(pid(200));
    let failed = pass(&world, &mut waits, start + SETTLE).await;
    assert!(failed.is_err());
    assert!(!world.ledger().is_member(&outsider()));
    spy.allow();
    settle(&world).await;
    assert!(!world.ledger().is_member(&outsider()));
    let held = frozen(&world, a);
    assert!(held.items.iter().any(|d| d.ts_micros == 17 * SECOND));
}

#[tokio::test]
async fn a_role_given_up_is_not_frozen_by_an_action() {
    let (world, a, z) = two_admins();
    world.given_record(10, a, AclKind::Revoke, a);
    world.given_grant(20, z, a);
    apply(&world, MemberAction::Exclude(z, None)).await;
    assert!(!world.ledger().standing.frozen.contains_key(&a));
    assert_eq!(world.live_of(world.me, &freeze_key(&a, 0)).await, None);
}

#[tokio::test]
async fn an_own_removal_under_an_earlier_vote_gets_an_own_cause() {
    let (world, a, d) = two_admins();
    apply(&world, MemberAction::Exclude(a, None)).await;
    world.given_exclude(15, d, a);
    settle(&world).await;
    assert!(world.live_of(world.me, &revoke_key(&a)).await.is_some());
}
