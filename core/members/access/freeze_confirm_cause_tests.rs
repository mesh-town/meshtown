//! The cause of the freeze of a former admin: a removal by the creator itself, unless the vote that
//! keeps the node off the list took the role.

use super::confirm_tests::settle;
use super::forgery_tests::{apply, forge};
use super::freeze_scene_tests::{roster_now, take_back};
use super::freeze_tests::{frozen, spied};
use super::support::*;
use crate::clock::unix_micros;
use crate::members::access::actions::MemberAction;
use crate::members::access::freeze::Decision;
use crate::members::access::record::{exclude_key, revoke_key, AclKind};
use crate::transport::net::contract::pid;
use crate::transport::net::PeerId;

const SECOND: u64 = 1_000_000;

/// The administrators `a` and `b`.
fn two_admins() -> (World, PeerId, PeerId) {
    let world = setup(Seat::Root);
    let (a, b) = (other_admin(), pid(5));
    world.given_administrator(a);
    world.given_administrator(b);
    (world, a, b)
}

/// `a` admitted the outsider at second 10, and `b` took its role at second 20.
fn taken_at_twenty() -> (World, PeerId, PeerId) {
    let (world, a, b) = two_admins();
    world.given_admit(10, a, outsider());
    world.given_record(20, b, AclKind::Revoke, a);
    (world, a, b)
}

async fn holds_after_a_forgery(world: &World, a: PeerId) {
    let before = roster_now(world).await;
    forge(world, a, pid(6), outsider());
    assert_eq!(roster_now(world).await, before);
    assert!(world.ledger().standing.frozen.contains_key(&a));
}

#[tokio::test]
async fn a_role_taken_by_another_admin_gets_an_own_cause() {
    let (world, a, _) = taken_at_twenty();
    settle(&world).await;
    let freeze = frozen(&world, a);
    assert_eq!((freeze.by, freeze.at_micros), (world.me, 20 * SECOND));
    assert_eq!(world.live_ts(&revoke_key(&a)).await, Some(20 * SECOND));
    let decision = Decision {
        ts_micros: 10 * SECOND,
        kind: AclKind::Admit,
        subject: outsider(),
    };
    assert_eq!(freeze.items, [decision]);
}

#[tokio::test]
async fn the_freeze_survives_the_removal_of_the_frozen_node_by_another_admin() {
    // given: `a` gave the role to `b`, and `b` took the role from `a`
    let world = setup(Seat::Root);
    let (a, b, d) = (other_admin(), pid(5), pid(7));
    world.given_administrator(a);
    world.given_administrator(d);
    world.given_admit(1, world.root, b);
    world.given_grant(3, a, b);
    world.given_admit(1, world.root, pid(6));
    world.given_admit(2, world.root, outsider());
    world.given_exclude(10, a, outsider());
    world.given_record(20, b, AclKind::Revoke, a);
    settle(&world).await;
    // when
    world.given_exclude(30, d, a);
    // then
    holds_after_a_forgery(&world, a).await;
}

#[tokio::test]
async fn the_freeze_survives_the_removal_of_the_common_granter() {
    // given: `g` gave the role to `a` and `b`, and `b` took the role from `a`
    let world = setup(Seat::Root);
    let (a, b, g) = (other_admin(), pid(5), pid(7));
    world.given_administrator(g);
    for n in [a, b] {
        world.given_admit(1, world.root, n);
        world.given_grant(3, g, n);
    }
    world.given_admit(1, world.root, pid(6));
    world.given_admit(2, world.root, outsider());
    world.given_exclude(10, a, outsider());
    world.given_record(20, b, AclKind::Revoke, a);
    settle(&world).await;
    // when
    apply(&world, MemberAction::Exclude(g, None)).await;
    // then
    holds_after_a_forgery(&world, a).await;
}

#[tokio::test]
async fn a_removed_node_keeps_the_cause_of_the_vote() {
    let (world, a, b) = two_admins();
    world.given_exclude(20, b, a);
    settle(&world).await;
    assert_eq!(frozen(&world, a).by, b);
    assert_eq!(world.live_of(world.me, &revoke_key(&a)).await, None);
    take_back(&world, b, exclude_key(&a));
    world.refresh().await;
    assert!(world.ledger().is_admin(&a));
}

#[tokio::test]
async fn a_node_admitted_again_gets_an_own_cause() {
    let (world, a, b) = two_admins();
    let d = pid(7);
    world.given_administrator(d);
    world.given_exclude(20, b, a);
    settle(&world).await;
    world.given_admit(30, d, a);
    settle(&world).await;
    assert_eq!(frozen(&world, a).by, world.me);
    assert!(world.live_of(world.me, &revoke_key(&a)).await.is_some());
    take_back(&world, b, exclude_key(&a));
    world.refresh().await;
    assert!(!world.ledger().is_admin(&a));
}

#[tokio::test]
async fn an_own_removal_that_was_overruled_gets_an_own_cause() {
    let (world, a, d) = two_admins();
    apply(&world, MemberAction::Exclude(a, None)).await;
    given_micros(&world, unix_micros(), d, AclKind::Admit, a);
    settle(&world).await;
    assert!(world.live_of(world.me, &revoke_key(&a)).await.is_some());
    take_back(&world, world.me, exclude_key(&a));
    world.refresh().await;
    assert!(!world.ledger().is_admin(&a));
}

#[tokio::test]
async fn a_grant_that_arrives_after_the_pass_holds() {
    let (world, a, _) = taken_at_twenty();
    let d = pid(7);
    world.given_administrator(d);
    settle(&world).await;
    assert_eq!(world.live_ts(&revoke_key(&a)).await, Some(20 * SECOND));
    world.given_grant(30, d, a);
    world.refresh().await;
    assert!(world.ledger().is_admin(&a));
}

#[tokio::test]
async fn a_live_own_revocation_is_not_written_again() {
    let (world, a, _) = taken_at_twenty();
    world.given_record(25, world.me, AclKind::Revoke, a);
    settle(&world).await;
    let freeze = frozen(&world, a);
    assert_eq!((freeze.by, freeze.at_micros), (world.me, 20 * SECOND));
    assert_eq!(world.live_ts(&revoke_key(&a)).await, Some(25 * SECOND));
}

#[tokio::test]
async fn a_later_takeback_moves_the_own_revocation() {
    let (world, a, _) = taken_at_twenty();
    take_back(&world, world.me, revoke_key(&a));
    settle(&world).await;
    let moved = world.live_ts(&revoke_key(&a)).await;
    assert!(moved.is_some_and(|at| at > 20 * SECOND), "{moved:?}");
    let freeze = frozen(&world, a);
    assert_eq!((freeze.by, freeze.at_micros), (world.me, 20 * SECOND));
}

#[tokio::test]
async fn a_freeze_older_than_the_grant_is_renewed() {
    // given: the freeze of second 10, then the role came and went
    let (mut world, a, b) = two_admins();
    let d = pid(7);
    world.given_administrator(d);
    world.given_record(10, b, AclKind::Revoke, a);
    settle(&world).await;
    assert_eq!(frozen(&world, a).at_micros, 10 * SECOND);
    world.given_grant(20, d, a);
    world.given_record(20, world.me, AclKind::Revoke, a);
    // when
    settle(&world).await;
    // then
    assert!(frozen(&world, a).at_micros >= 20 * SECOND);
    let spy = spied(&mut world);
    settle(&world).await;
    assert_eq!(spy.writes(), []);
}

#[tokio::test]
async fn a_second_pass_writes_nothing_after_an_own_cause() {
    let (mut world, ..) = taken_at_twenty();
    settle(&world).await;
    let spy = spied(&mut world);
    settle(&world).await;
    assert_eq!(spy.writes(), []);
}

#[tokio::test]
async fn an_action_names_the_other_removal_at_once_and_a_pass_replaces_it() {
    // given: `b` took the role from `a`, and a grant of `z` keeps it
    let (world, a, b) = two_admins();
    let z = pid(7);
    world.given_administrator(z);
    world.given_record(10, b, AclKind::Revoke, a);
    world.given_grant(20, z, a);
    // when
    apply(&world, MemberAction::Exclude(z, None)).await;
    // then
    assert_eq!(frozen(&world, a).by, b);
    settle(&world).await;
    assert_eq!(frozen(&world, a).by, world.me);
}
