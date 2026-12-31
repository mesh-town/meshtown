//! A node that gets its own admission or grant written again keeps the members and the admins that
//! the list had through the older record.

use std::sync::Arc;

use bytes::Bytes;

use super::confirm_tests::settle;
use super::freeze_scene_tests::take_back;
use super::freeze_tests::spied;
use super::keep_list_scene_tests::*;
use super::support::*;
use crate::members::access::actions::{ActionRefusal, MemberAction};
use crate::members::access::record::{admit_key, key_for, AclKind, RECORD_TIME_END_MICROS};
use crate::members::access::tally::Exclusion;
use crate::members::access::write_spy::{Write, WriteSpy};
use crate::transport::net::{PeerId, ReplicaEntry};

const SECOND: u64 = 1_000_000;

fn p() -> PeerId {
    other_admin()
}

fn b() -> PeerId {
    second_admin()
}

/// A second member without the role.
fn y() -> PeerId {
    third_admin()
}

/// The creator `me` gave the role to B and P.
fn two_admins() -> World {
    let world = empty_world();
    for node in [b(), p()] {
        world.given_administrator(node);
    }
    world
}

/// P let X in at second 4.
fn let_in_by_p() -> World {
    let world = two_admins();
    world.given_admit(4, p(), x());
    world
}

/// B takes the role of P at second `at`, and `me` gives it back.
async fn new_grant(world: &World, at: u64) {
    world.given_record(at, b(), AclKind::Revoke, p());
    assert_eq!(world.apply(MemberAction::Grant(p())).await, Ok(true));
}

async fn refused_without_writes(world: &mut World, act: MemberAction) {
    world.refresh().await;
    let spy: Arc<WriteSpy> = spied(world);
    assert_eq!(world.apply(act).await, Err(ActionRefusal::NoEffect));
    assert_eq!(spy.keys(), Vec::<Vec<u8>>::new());
}

async fn own_time(world: &World, kind: AclKind, s: PeerId) -> Option<u64> {
    world.live_ts(&key_for(kind, &s)).await
}

#[tokio::test]
async fn a_new_grant_keeps_the_members_that_the_admin_let_in() {
    let world = let_in_by_p();
    new_grant(&world, 6).await;
    let ledger = world.ledger();
    assert!(ledger.is_member(&x()) && ledger.is_admin(&p()));
    assert_eq!(
        own_time(&world, AclKind::Admit, x()).await,
        Some(4 * SECOND)
    );
}

#[tokio::test]
async fn a_new_grant_keeps_the_roles_that_the_admin_gave() {
    let world = two_admins();
    world.given_admit(1, world.me, q());
    world.given_admit(1, world.me, y());
    world.given_grant(3, p(), q());
    world.given_admit(4, q(), x());
    world.given_exclude(5, q(), y());
    new_grant(&world, 6).await;
    let ledger = world.ledger();
    assert!(ledger.is_admin(&q()) && ledger.is_member(&x()));
    assert_eq!(own_time(&world, AclKind::Admit, x()).await, None);
    let removed = Exclusion::removed(q(), 5 * SECOND);
    assert_eq!(ledger.excluded.get(&y()), Some(&removed));
}

#[tokio::test]
async fn the_old_time_keeps_the_decisions_of_the_node() {
    let world = let_in_by_p();
    world.given_admit(1, world.me, y());
    world.given_grant(5, b(), x());
    world.given_exclude(6, x(), y());
    new_grant(&world, 8).await;
    let ledger = world.ledger();
    assert!(ledger.is_admin(&x()));
    let removed = Exclusion::removed(x(), 6 * SECOND);
    assert_eq!(ledger.excluded.get(&y()), Some(&removed));
}

#[tokio::test]
async fn an_own_older_grant_under_the_copy() {
    let world = two_admins();
    world.given_admit(1, world.me, q());
    world.given_grant(3, world.me, q());
    world.given_admit(4, q(), x());
    world.given_record(5, b(), AclKind::Revoke, q());
    world.given_grant(8, p(), q());
    new_grant(&world, 10).await;
    let ledger = world.ledger();
    assert!(ledger.is_admin(&q()) && ledger.is_member(&x()));
}

#[tokio::test]
async fn a_later_own_admission_under_the_copy() {
    let world = let_in_by_p();
    world.given_grant(5, b(), x());
    world.given_admit(7, world.me, x());
    new_grant(&world, 8).await;
    let ledger = world.ledger();
    assert!(ledger.is_member(&x()) && ledger.is_admin(&x()));
}

/// The role of `me` is younger than the admission of X: `me` got it from B, gave the role to P, P let
/// X in, and then the root took the role of `me` and Q gave it again.
#[tokio::test]
async fn another_admin_keeps_them_too() {
    let root = crate::transport::net::contract::pid(2);
    let world = build(root);
    let me = world.me;
    for node in [me, b(), p(), q()] {
        world.given_admit(1, root, node);
    }
    for node in [b(), q()] {
        world.given_grant(1, root, node);
    }
    world.given_grant(2, b(), me);
    world.given_grant(3, me, p());
    world.given_admit(4, p(), x());
    world.given_record(5, root, AclKind::Revoke, me);
    world.given_grant(6, q(), me);
    new_grant(&world, 7).await;
    let ledger = world.ledger();
    assert!(ledger.is_member(&x()) && ledger.is_admin(&p()));
    // The copy is later than the second grant of the own role.
    let time = own_time(&world, AclKind::Admit, x()).await;
    assert_eq!(time, Some(6 * SECOND + 1));
}

#[tokio::test]
async fn a_removed_node_does_not_come_back() {
    let mut world = let_in_by_p();
    world.given_exclude(5, b(), x());
    world.given_record(6, b(), AclKind::Revoke, p());
    world.refresh().await;
    let spy = spied(&mut world);
    assert_eq!(world.apply(MemberAction::Grant(p())).await, Ok(true));
    assert!(!world.ledger().is_member(&x()));
    assert_eq!(spy.keys(), vec![key_for(AclKind::Grant, &p())]);
}

/// An exclusion voids the earlier records of P, so no node that P appointed can let P in again. Q has
/// its role from the creator here.
#[tokio::test]
async fn the_returned_admin_does_not_lose_its_membership() {
    let world = two_admins();
    world.given_administrator(q());
    world.given_exclude(3, b(), p());
    world.given_admit(4, q(), p());
    world.given_grant(5, q(), p());
    new_grant(&world, 6).await;
    let ledger = world.ledger();
    assert!(ledger.is_member(&p()) && ledger.is_admin(&p()));
}

#[tokio::test]
async fn an_own_role_that_hangs_on_the_grant_stops_the_action() {
    let root = crate::transport::net::contract::pid(2);
    let mut world = build(root);
    let me = world.me;
    for node in [me, b(), p()] {
        world.given_admit(1, root, node);
    }
    world.given_grant(1, root, b());
    world.given_grant(2, root, me);
    world.given_grant(3, me, p());
    world.given_record(4, b(), AclKind::Revoke, me);
    world.given_grant(5, p(), me);
    world.given_record(6, b(), AclKind::Revoke, p());
    refused_without_writes(&mut world, MemberAction::Grant(p())).await;
}

#[tokio::test]
async fn a_return_after_an_exclusion_brings_nobody() {
    let world = let_in_by_p();
    remove_and_return(&world).await;
    assert!(!world.ledger().is_member(&x()));
    assert_eq!(own_time(&world, AclKind::Admit, x()).await, None);
}

/// B took the role of P, and a pass wrote the freeze. Then P dated a new admission back and took
/// back the admission of X.
#[tokio::test]
async fn a_forged_admission_after_the_freeze_is_not_copied() {
    let world = let_in_by_p();
    world.given_record(6, b(), AclKind::Revoke, p());
    world.refresh().await;
    settle(&world).await;
    world.refresh().await;
    assert!(world.ledger().standing.frozen.contains_key(&p()));
    given_micros(&world, 5 * SECOND, p(), AclKind::Admit, y());
    take_back(&world, p(), admit_key(&x()));
    assert_eq!(world.apply(MemberAction::Grant(p())).await, Ok(true));
    let ledger = world.ledger();
    assert!(ledger.is_member(&x()) && ledger.is_admin(&p()));
    assert!(!ledger.is_member(&y()));
}

#[tokio::test]
async fn a_refused_grant_keeps_the_own_revocation() {
    let mut world = let_in_by_p();
    world.given_record(6, b(), AclKind::Revoke, p());
    world.given_record(7, world.me, AclKind::Revoke, p());
    take_back_at_the_end(&world);
    refused_without_writes(&mut world, MemberAction::Grant(p())).await;
    assert_eq!(
        own_time(&world, AclKind::Revoke, p()).await,
        Some(7 * SECOND)
    );
}

#[tokio::test]
async fn grant_after_the_own_revoke_only_withdraws_it() {
    let mut world = let_in_by_p();
    world.given_record(6, world.me, AclKind::Revoke, p());
    world.refresh().await;
    let spy = spied(&mut world);
    assert_eq!(world.apply(MemberAction::Grant(p())).await, Ok(true));
    assert!(world.ledger().is_admin(&p()) && world.ledger().is_member(&x()));
    assert_eq!(
        spy.writes(),
        vec![(Write::Del, key_for(AclKind::Revoke, &p()))]
    );
}

#[tokio::test]
async fn the_copies_go_before_the_new_record() {
    let mut world = let_in_by_p();
    world.given_grant(5, p(), x());
    world.given_record(6, b(), AclKind::Revoke, p());
    world.refresh().await;
    let spy = spied(&mut world);
    assert_eq!(world.apply(MemberAction::Grant(p())).await, Ok(true));
    let want = [AclKind::Admit, AclKind::Grant].map(|k| key_for(k, &x()));
    let mut want = want.to_vec();
    want.push(key_for(AclKind::Grant, &p()));
    assert_eq!(spy.keys(), want);
}

#[tokio::test]
async fn a_failed_copy_stops_the_action() {
    let mut world = let_in_by_p();
    world.given_record(6, b(), AclKind::Revoke, p());
    world.refresh().await;
    let spy = spied(&mut world);
    spy.refuse(&admit_key(&x()));
    let result = world.apply(MemberAction::Grant(p())).await;
    assert!(matches!(result, Err(ActionRefusal::Write(_))), "{result:?}");
    assert_eq!(spy.keys(), Vec::<Vec<u8>>::new());
}

#[tokio::test]
async fn an_addition_at_the_end_of_record_time_stops_the_action() {
    let mut world = let_in_by_p();
    world.given_record(6, b(), AclKind::Revoke, p());
    take_back_at_the_end(&world);
    refused_without_writes(&mut world, MemberAction::Grant(p())).await;
}

/// A withdrawn own admission of X with the last time that a record can have.
fn take_back_at_the_end(world: &World) {
    world.shared.put_raw(ReplicaEntry {
        author: world.me,
        key: admit_key(&x()),
        value: Bytes::new(),
        ts_micros: RECORD_TIME_END_MICROS - 1,
    });
}
