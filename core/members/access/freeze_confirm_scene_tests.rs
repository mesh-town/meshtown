//! Scenes of the freezes that the creator writes after a role was lost: what a former admin can
//! change afterwards, and what an action writes at once.

use std::time::{Duration, Instant};

use super::confirm_tests::{pass, settle, with_a_given_up_role, with_a_voided_grant};
use super::freeze_scene_tests::{roster, roster_now, take_back};
use super::freeze_tests::{frozen, spied};
use super::support::*;
use crate::clock::unix_micros;
use crate::members::access::actions::{ActionRefusal, MemberAction};
use crate::members::access::freeze::freeze_key;
use crate::members::access::freeze_confirm::{Waits, SETTLE};
use crate::members::access::record::{exclude_key, revoke_key, AclKind};
use crate::members::access::record_input::tally_input;
use crate::members::access::tally::tally;
use crate::transport::net::contract::pid;
use crate::transport::net::PeerId;

/// The node takes its own records back and dates an admission back. A departure dated before the
/// role is moved after it: without the freeze it would count as written by an admin.
fn forge(world: &World, who: PeerId, left: bool) {
    take_back(world, who, revoke_key(&who));
    if left {
        take_back(world, who, exclude_key(&who));
    }
    world.given_admit(4, who, pid(10));
}

/// The pass keeps the list, and no later record of `a` changes it.
async fn keeps_the_list(world: World, left: bool) {
    let a = other_admin();
    let before = roster_now(&world).await;
    settle(&world).await;
    assert_eq!(roster_now(&world).await, before);
    assert_eq!(frozen(&world, a).by, world.me);
    assert!(world.live_of(world.me, &revoke_key(&a)).await.is_some());
    forge(&world, a, left);
    assert_eq!(roster_now(&world).await, before);
}

#[tokio::test]
async fn a_role_lost_with_its_granter_is_frozen() {
    keeps_the_list(with_a_voided_grant(10_000_000), false).await;
}

#[tokio::test]
async fn a_backdated_leave_is_frozen() {
    let world = setup(Seat::Root);
    let a = other_admin();
    world.given_administrator(a);
    world.given_admit(10, a, outsider());
    given_micros(&world, 1_500_000, a, AclKind::Exclude, a);
    keeps_the_list(world, true).await;
}

#[tokio::test]
async fn a_role_given_up_is_frozen() {
    let world = with_a_given_up_role();
    world.given_admit(5, other_admin(), outsider());
    keeps_the_list(world, false).await;
}

#[tokio::test]
async fn a_freeze_of_a_role_given_up_survives_a_removal() {
    let world = with_a_given_up_role();
    let (a, b) = (other_admin(), pid(5));
    world.given_administrator(b);
    settle(&world).await;
    given_micros(&world, unix_micros(), b, AclKind::Exclude, a);
    world.refresh().await;
    assert!(world.ledger().standing.frozen.contains_key(&a));
}

/// `a` lost the role to `b` and has a freeze.
async fn taken_and_frozen() -> World {
    let world = setup(Seat::Root);
    let (a, b) = (other_admin(), pid(5));
    world.given_administrator(a);
    world.given_administrator(b);
    world.given_record(10, b, AclKind::Revoke, a);
    settle(&world).await;
    assert_eq!(frozen(&world, a).by, world.me);
    world
}

/// `a` lost the role to `b`, and the removal of the granter of its second role left a freeze that
/// names `b`.
async fn frozen_by_an_action() -> World {
    let world = setup(Seat::Root);
    let (a, b, z) = (other_admin(), pid(5), pid(6));
    for n in [a, b, z] {
        world.given_administrator(n);
    }
    world.given_record(10, b, AclKind::Revoke, a);
    world.given_grant(20, z, a);
    assert_eq!(world.apply(MemberAction::Exclude(z, None)).await, Ok(true));
    assert_eq!(frozen(&world, a).by, b);
    world
}

#[tokio::test]
async fn the_creator_withdraws_the_freeze_of_an_admin() {
    let world = taken_and_frozen().await;
    let (a, b, c) = (other_admin(), pid(5), pid(6));
    world.given_administrator(c);
    given_micros(&world, unix_micros(), b, AclKind::Grant, a);
    let (mut waits, start) = (Waits::default(), Instant::now());
    let key = freeze_key(&a, 0);
    pass(&world, &mut waits, start).await.unwrap();
    pass(&world, &mut waits, start + SETTLE).await.unwrap();
    assert!(world.live_of(world.me, &key).await.is_some());
    waits.note_sync(pid(200));
    pass(&world, &mut waits, start + SETTLE).await.unwrap();
    assert_eq!(world.live_of(world.me, &key).await, None);
    // when: the third administrator removes the one that gave the role back
    given_micros(&world, unix_micros(), c, AclKind::Exclude, b);
    world.refresh().await;
    // then: the list is the one without any freeze
    let entries = world.shared_entries().await;
    let (mut input, _) = tally_input(world.root, world.me, &entries);
    input.freezes.clear();
    assert_eq!(roster(&world.ledger()), roster(&tally(&input)));
    // the revocation that the pass wrote stays
    assert!(!world.ledger().is_admin(&a));
}

#[tokio::test]
async fn a_freeze_that_names_an_older_removal_is_withdrawn() {
    // given: c took the role and b gave it back and took it again
    let world = setup(Seat::Root);
    let (a, b, c) = (other_admin(), pid(5), pid(6));
    for n in [a, b, c] {
        world.given_administrator(n);
    }
    world.given_record(10, c, AclKind::Revoke, a);
    settle(&world).await;
    world.given_grant(20, b, a);
    world.given_record(30, b, AclKind::Revoke, a);
    // when
    let (mut waits, start) = (Waits::default(), Instant::now());
    let key = freeze_key(&a, 0);
    pass(&world, &mut waits, start).await.unwrap();
    waits.note_sync(pid(200));
    pass(&world, &mut waits, start + Duration::from_secs(1))
        .await
        .unwrap();
    // then: the old one is gone, and the new one follows after the wait
    assert_eq!(world.live_of(world.me, &key).await, None);
    pass(&world, &mut waits, start + SETTLE).await.unwrap();
    assert_eq!(frozen(&world, a).by, world.me);
}

#[tokio::test]
async fn a_role_lost_again_is_frozen_at_once() {
    let world = setup(Seat::Root);
    let (a, z) = (other_admin(), pid(5));
    world.given_administrator(a);
    world.given_administrator(z);
    assert_eq!(world.apply(MemberAction::Revoke(a)).await, Ok(true));
    given_micros(&world, unix_micros(), z, AclKind::Grant, a);
    world.refresh().await;
    assert!(world.ledger().is_admin(&a));
    assert_eq!(world.apply(MemberAction::Exclude(z, None)).await, Ok(true));
    assert!(world.ledger().standing.frozen.contains_key(&a));
}

#[tokio::test]
async fn a_lost_role_that_can_return_waits() {
    let mut world = setup(Seat::Root);
    let (a, z) = (other_admin(), pid(5));
    world.given_administrator(z);
    world.given_admit(1, world.root, a);
    world.given_grant(3, z, a);
    let spy = spied(&mut world);
    assert_eq!(world.apply(MemberAction::Exclude(z, None)).await, Ok(true));
    assert!(!world.ledger().is_admin(&a));
    let touched = [freeze_key(&a, 0), revoke_key(&a)];
    assert!(!spy.keys().iter().any(|k| touched.contains(k)));
    assert_eq!(world.apply(MemberAction::Unexclude(z)).await, Ok(true));
    assert!(world.ledger().is_admin(&a));
}

#[tokio::test]
async fn a_stopped_exclusion_keeps_the_freeze() {
    let mut world = frozen_by_an_action().await;
    let a = other_admin();
    spied(&mut world).refuse(&exclude_key(&a));
    let result = world.apply(MemberAction::Exclude(a, None)).await;
    assert!(matches!(result, Err(ActionRefusal::Write(_))), "{result:?}");
    world.refresh().await;
    assert_eq!(frozen(&world, a).by, world.me);
}

#[tokio::test]
async fn the_own_cause_is_written_by_a_pass() {
    // given: the exclusion is written, and its freeze is not
    let world = frozen_by_an_action().await;
    let a = other_admin();
    given_micros(&world, unix_micros(), world.me, AclKind::Exclude, a);
    // when: one pass without a reconciliation
    pass(&world, &mut Waits::default(), Instant::now())
        .await
        .unwrap();
    assert_eq!(frozen(&world, a).by, pid(5));
    settle(&world).await;
    assert_eq!(frozen(&world, a).by, world.me);
    assert!(world.live_of(world.me, &revoke_key(&a)).await.is_some());
}

/// `b` took the role, and the creator excluded the node.
async fn excluded_after_a_revocation() -> World {
    let world = setup(Seat::Root);
    let (a, b) = (other_admin(), pid(5));
    world.given_administrator(a);
    world.given_administrator(b);
    world.given_record(10, b, AclKind::Revoke, a);
    assert_eq!(world.apply(MemberAction::Exclude(a, None)).await, Ok(true));
    world
}

#[tokio::test]
async fn unexclude_keeps_the_node_frozen() {
    let world = excluded_after_a_revocation().await;
    let a = other_admin();
    assert_eq!(world.apply(MemberAction::Unexclude(a)).await, Ok(true));
    assert_eq!(frozen(&world, a).by, world.me);
}

#[tokio::test]
async fn a_failed_freeze_leaves_the_action_done() {
    // given: b took the role from `a`, and a grant of z keeps it, no pass
    let mut world = setup(Seat::Root);
    let (a, b, z) = (other_admin(), pid(5), pid(6));
    for n in [a, b, z] {
        world.given_administrator(n);
    }
    world.given_record(10, b, AclKind::Revoke, a);
    world.given_grant(20, z, a);
    let spy = spied(&mut world);
    spy.refuse(&freeze_key(&a, 0));
    // when
    assert_eq!(world.apply(MemberAction::Exclude(z, None)).await, Ok(true));
    // then
    assert!(!world.ledger().is_member(&z));
    assert!(!world.ledger().standing.frozen.contains_key(&a));
    spy.allow();
    settle(&world).await;
    assert_eq!(frozen(&world, a).by, world.me);
}
