//! A former admin changes its records, and the creator removes a node and takes the removal back:
//! the list must not read the live records of the former admin.

use std::time::Instant;

use super::confirm_tests::{settle, with_a_given_up_role};
use super::freeze_scene_tests::take_back;
use super::freeze_tests::{frozen, spied};
use super::support::*;
use crate::clock::unix_micros;
use crate::members::access::actions::{ActionRefusal, MemberAction};
use crate::members::access::freeze::{freeze_key, FREEZE_PREFIX};
use crate::members::access::freeze_confirm::Waits;
use crate::members::access::record::{exclude_key, revoke_key, AclKind};
use crate::transport::net::contract::pid;
use crate::transport::net::PeerId;

const SECOND_ADMIN: u8 = 5;
const HELPER: u8 = 6;

/// `a` excluded `x`, and `b` took the role from `a`; `s` is a plain member.
pub(super) fn lost_role() -> (World, [PeerId; 4]) {
    let world = setup(Seat::Root);
    let (a, b, s, x) = (other_admin(), pid(SECOND_ADMIN), pid(HELPER), outsider());
    world.given_administrator(a);
    world.given_administrator(b);
    world.given_admit(1, world.root, s);
    world.given_admit(2, world.root, x);
    world.given_exclude(10, a, x);
    world.given_record(20, b, AclKind::Revoke, a);
    (world, [a, b, s, x])
}

/// `a` takes its exclusion of `x` back and gives `s` the role before it lost its own; `s` gives it
/// back.
pub(super) fn forge(world: &World, a: PeerId, s: PeerId, x: PeerId) {
    take_back(world, a, exclude_key(&x));
    world.given_record(15, a, AclKind::Grant, s);
    world.given_grant(21, s, a);
}

/// The removal of `z`, which granted the role of `a` again, leaves a freeze that names the node
/// which took the role before.
pub(super) async fn frozen_by_an_action(world: &World, a: PeerId) {
    let z = pid(8);
    world.given_administrator(z);
    world.given_grant(30, z, a);
    apply(world, MemberAction::Exclude(z, None)).await;
}

pub(super) async fn apply(world: &World, action: MemberAction) {
    assert_eq!(world.apply(action).await, Ok(true));
}

pub(super) fn holds(world: &World, a: PeerId, s: PeerId, x: PeerId) {
    let l = world.ledger();
    assert!(l.standing.frozen.contains_key(&a));
    assert!(!l.is_admin(&a));
    assert!(!l.is_admin(&s));
    assert!(!l.is_member(&x));
}

#[tokio::test]
async fn unexclude_does_not_read_the_live_records_of_a_former_admin() {
    let (world, [a, _, s, x]) = lost_role();
    settle(&world).await;
    forge(&world, a, s, x);
    apply(&world, MemberAction::Exclude(a, None)).await;
    apply(&world, MemberAction::Unexclude(a)).await;
    holds(&world, a, s, x);
}

#[tokio::test]
async fn the_same_without_an_earlier_freeze() {
    let (world, [a, _, s, x]) = lost_role();
    apply(&world, MemberAction::Exclude(a, None)).await;
    forge(&world, a, s, x);
    apply(&world, MemberAction::Unexclude(a)).await;
    holds(&world, a, s, x);
}

#[tokio::test]
async fn removing_the_remover_keeps_the_freeze_of_an_excluded_node() {
    let (world, [a, b, _, x]) = lost_role();
    let d = pid(7);
    world.given_administrator(d);
    world.given_exclude(30, d, a);
    // one wait for the freeze, one for the own cause
    settle(&world).await;
    settle(&world).await;
    take_back(&world, a, exclude_key(&x));
    apply(&world, MemberAction::Exclude(b, None)).await;
    let l = world.ledger();
    assert!(!l.is_member(&a));
    assert!(!l.is_member(&x));
}

#[tokio::test]
async fn excluding_the_granter_of_the_remover_keeps_the_freeze() {
    let world = setup(Seat::Root);
    let (a, b, s, x) = (other_admin(), pid(SECOND_ADMIN), pid(HELPER), outsider());
    world.given_administrator(a);
    world.given_admit(1, world.root, b);
    world.given_grant(2, a, b);
    world.given_admit(3, world.root, s);
    world.given_admit(4, world.root, x);
    world.given_exclude(10, a, x);
    world.given_record(20, b, AclKind::Revoke, a);
    settle(&world).await;
    take_back(&world, a, exclude_key(&x));
    world.given_record(15, a, AclKind::Grant, s);
    apply(&world, MemberAction::Exclude(a, None)).await;
    assert!(!world.ledger().is_member(&x));
    assert!(!world.ledger().is_admin(&s));
    apply(&world, MemberAction::Unexclude(a)).await;
    assert!(world.ledger().is_member(&a));
    holds(&world, a, s, x);
}

#[tokio::test]
async fn the_own_cause_is_written_before_the_exclusion() {
    let (mut world, [a, ..]) = lost_role();
    let spy = spied(&mut world);
    apply(&world, MemberAction::Exclude(a, None)).await;
    let keys = [revoke_key(&a), freeze_key(&a, 0), exclude_key(&a)];
    assert_eq!(spy.keys(), keys);
}

#[tokio::test]
async fn a_said_own_cause_is_not_written_again() {
    let mut world = with_a_given_up_role();
    settle(&world).await;
    let a = other_admin();
    let at = frozen(&world, a).at_micros;
    let spy = spied(&mut world);
    apply(&world, MemberAction::Exclude(a, None)).await;
    assert_eq!(spy.keys(), [exclude_key(&a)]);
    assert_eq!(frozen(&world, a).at_micros, at);
}

#[tokio::test]
async fn unexclude_gives_the_role_back_to_an_admin() {
    let mut world = setup(Seat::Root);
    let a = other_admin();
    world.given_administrator(a);
    let spy = spied(&mut world);
    apply(&world, MemberAction::Exclude(a, None)).await;
    settle(&world).await;
    apply(&world, MemberAction::Unexclude(a)).await;
    assert!(world.ledger().is_admin(&a));
    assert!(!spy.keys().contains(&revoke_key(&a)));
}

#[tokio::test]
async fn a_failed_freeze_after_the_own_revoke_keeps_the_old_one() {
    let (mut world, [a, b, ..]) = lost_role();
    frozen_by_an_action(&world, a).await;
    let spy = spied(&mut world);
    spy.refuse(FREEZE_PREFIX);
    let result = world.apply(MemberAction::Exclude(a, None)).await;
    assert!(matches!(result, Err(ActionRefusal::Write(_))), "{result:?}");
    world.refresh().await;
    assert!(world.live_of(world.me, &revoke_key(&a)).await.is_some());
    assert!(world.live_of(world.me, &exclude_key(&a)).await.is_none());
    assert_eq!(frozen(&world, a).by, b);
    // the exclusion comes from elsewhere: a pass writes the freeze later
    world.given_exclude(40, pid(SECOND_ADMIN), a);
    spy.allow();
    settle(&world).await;
    assert_eq!(frozen(&world, a).by, world.me);
}

#[tokio::test]
async fn a_reconciliation_with_the_node_itself_does_not_count() {
    let mut waits = Waits::default();
    waits.add(pid(SECOND_ADMIN), Instant::now());
    waits.note_sync(pid(SECOND_ADMIN));
    assert_eq!(waits.state(&pid(SECOND_ADMIN)), Some(false));
    waits.note_sync(pid(HELPER));
    assert_eq!(waits.state(&pid(SECOND_ADMIN)), Some(true));
}

#[tokio::test]
async fn an_idle_own_freeze_is_renewed_before_the_exclusion() {
    // given: the creator took the role from `a`, `b` gave it back and took it again, no pass
    let world = setup(Seat::Root);
    let (a, b, x) = (other_admin(), pid(SECOND_ADMIN), outsider());
    world.given_administrator(a);
    world.given_administrator(b);
    world.given_admit(1, world.root, x);
    apply(&world, MemberAction::Revoke(a)).await;
    given_micros(&world, unix_micros(), b, AclKind::Grant, a);
    given_micros(&world, unix_micros(), a, AclKind::Exclude, x);
    given_micros(&world, unix_micros(), b, AclKind::Revoke, a);
    world.refresh().await;
    assert!(!world.ledger().standing.frozen.contains_key(&a));
    // when
    apply(&world, MemberAction::Exclude(a, None)).await;
    // then
    assert!(world.ledger().standing.frozen.contains_key(&a));
    assert!(!world.ledger().is_member(&x));
    take_back(&world, a, exclude_key(&x));
    apply(&world, MemberAction::Unexclude(a)).await;
    assert!(!world.ledger().is_member(&x));
}
