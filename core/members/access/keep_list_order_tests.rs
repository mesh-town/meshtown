//! The cases in which the first own record of a key, or the order of the copies, decides the list.

use super::confirm_tests::settle;
use super::freeze_tests::spied;
use super::keep_list_scene_tests::*;
use super::support::*;
use crate::clock::unix_micros;
use crate::members::access::actions::{ActionRefusal, MemberAction};
use crate::members::access::record::{admit_key, key_for, AclKind, RECORD_TIME_END_MICROS};
use crate::transport::net::contract::pid;
use crate::transport::net::PeerId;

const SECOND: u64 = 1_000_000;

fn p() -> PeerId {
    other_admin()
}

fn b() -> PeerId {
    second_admin()
}

fn c() -> PeerId {
    third_admin()
}

/// `me` has no grant of P: B gave the role to P, C took it, and a pass wrote the freeze.
async fn role_of_another_admin() -> World {
    let world = empty_world();
    for node in [b(), c()] {
        world.given_administrator(node);
    }
    for node in [p(), q()] {
        world.given_admit(1, world.me, node);
    }
    world.given_grant(3, b(), p());
    world.given_admit(4, p(), outsider());
    world.given_record(6, c(), AclKind::Revoke, p());
    world.refresh().await;
    settle(&world).await;
    world.refresh().await;
    assert!(world.ledger().standing.frozen.contains_key(&p()));
    world
}

async fn grant_p(world: &World) {
    assert_eq!(world.apply(MemberAction::Grant(p())).await, Ok(true));
    assert!(world.ledger().is_admin(&p()));
}

#[tokio::test]
async fn a_new_grant_after_the_role_of_another_admin_keeps_the_members() {
    let world = role_of_another_admin().await;
    given_micros(&world, 5 * SECOND, p(), AclKind::Exclude, q());
    grant_p(&world).await;
    assert!(world.ledger().is_member(&q()));
}

#[tokio::test]
async fn a_new_grant_after_the_role_of_another_admin_brings_nobody() {
    let world = role_of_another_admin().await;
    given_micros(&world, 5 * SECOND, p(), AclKind::Admit, x());
    grant_p(&world).await;
    assert!(!world.ledger().is_member(&x()));
}

/// Q gave the role to R on the role that `me` gave to Q. P gave Q the role again later. Q has a
/// lower id than R.
fn two_grants_to_copy() -> (World, PeerId, PeerId) {
    let mut nodes = [pid(7), pid(8)];
    nodes.sort();
    let [q, r] = nodes;
    let world = empty_world();
    for node in [b(), p()] {
        world.given_administrator(node);
    }
    world.given_admit(1, world.me, q);
    world.given_admit(1, world.me, r);
    world.given_grant(3, world.me, q);
    world.given_grant(4, q, r);
    world.given_record(5, b(), AclKind::Revoke, q);
    world.given_grant(8, p(), q);
    world.given_record(10, b(), AclKind::Revoke, p());
    (world, q, r)
}

#[tokio::test]
async fn an_older_grant_is_copied_first() {
    let (mut world, q, r) = two_grants_to_copy();
    world.refresh().await;
    let spy = spied(&mut world);
    grant_p(&world).await;
    let want = [r, q, p()].map(|s| key_for(AclKind::Grant, &s));
    assert_eq!(spy.keys(), want);
}

#[tokio::test]
async fn a_failed_copy_of_a_later_grant_leaves_the_role() {
    let (mut world, q, r) = two_grants_to_copy();
    world.refresh().await;
    let spy = spied(&mut world);
    spy.refuse(&key_for(AclKind::Grant, &q));
    let result = world.apply(MemberAction::Grant(p())).await;
    assert!(matches!(result, Err(ActionRefusal::Write(_))), "{result:?}");
    world.refresh().await;
    assert!(world.ledger().is_admin(&r));
}

/// Without the floor of the list without the revocation, the grant is earlier than the records of P
/// and Q with later dates, and `me` must remove the role of Q.
#[tokio::test]
async fn a_new_grant_is_after_the_records_that_count_without_the_revocation() {
    let mut world = empty_world();
    world.given_administrator(b());
    world.given_admit(1, world.me, p());
    world.given_admit(1, world.me, q());
    world.given_grant(3, b(), p());
    world.given_record(6, world.me, AclKind::Revoke, p());
    let later = in_an_hour();
    world.given_grant(later, p(), q());
    world.given_record(later + 60, q(), AclKind::Revoke, p());
    world.refresh().await;
    let spy = spied(&mut world);
    grant_p(&world).await;
    assert_eq!(spy.keys(), vec![key_for(AclKind::Grant, &p())]);
}

/// The author of each missing record waits for a copy too, so all copies go in one round. X gave the
/// role to Q, and Q let X in.
#[tokio::test]
async fn records_that_wait_for_each_other_are_copied_together() {
    let world = empty_world();
    for node in [b(), p()] {
        world.given_administrator(node);
    }
    world.given_admit(1, world.me, q());
    world.given_grant(3, p(), q());
    world.given_admit(4, q(), x());
    world.given_grant(5, b(), x());
    world.given_record(6, b(), AclKind::Revoke, q());
    world.given_grant(8, x(), q());
    world.given_record(10, b(), AclKind::Revoke, p());
    grant_p(&world).await;
    let ledger = world.ledger();
    assert!(ledger.is_admin(&q()) && ledger.is_admin(&x()));
    assert_eq!(world.live_ts(&admit_key(&x())).await, Some(4 * SECOND));
}

async fn refused_without_writes(world: &mut World) {
    world.refresh().await;
    let spy = spied(world);
    let result = world.apply(MemberAction::Grant(p())).await;
    assert_eq!(result, Err(ActionRefusal::NoEffect));
    assert_eq!(spy.keys(), Vec::<Vec<u8>>::new());
}

/// B took the role of P. P also dated a loss of its own role at `at_micros`: it counts as soon as
/// P has the role again.
fn own_loss_at(at_micros: u64) -> World {
    let world = empty_world();
    for node in [b(), p()] {
        world.given_administrator(node);
    }
    world.given_record(6, b(), AclKind::Revoke, p());
    given_micros(&world, at_micros, p(), AclKind::Revoke, p());
    world
}

#[tokio::test]
async fn a_grant_goes_after_the_own_later_revocation_of_the_node() {
    let world = own_loss_at(in_an_hour() * SECOND);
    world.refresh().await;
    grant_p(&world).await;
}

#[tokio::test]
async fn a_grant_that_the_node_cannot_get_writes_nothing() {
    let mut world = own_loss_at(RECORD_TIME_END_MICROS - 1);
    refused_without_writes(&mut world).await;
}

/// The withdrawal alone would count the exclusion that P wrote without the role.
#[tokio::test]
async fn a_takeback_that_would_remove_a_node_is_not_alone() {
    let mut world = empty_world();
    world.given_administrator(p());
    world.given_admit(1, world.me, q());
    world.given_record(6, world.me, AclKind::Revoke, p());
    world.given_exclude(7, p(), q());
    world.refresh().await;
    let spy = spied(&mut world);
    grant_p(&world).await;
    assert!(world.ledger().is_member(&q()));
    assert_eq!(spy.keys(), vec![key_for(AclKind::Grant, &p())]);
}

/// The first step must not let in the node that P dated back; the second would keep it.
#[tokio::test]
async fn two_new_grants_after_a_freeze_bring_nobody() {
    let world = empty_world();
    for node in [b(), p()] {
        world.given_administrator(node);
    }
    world.given_admit(4, p(), outsider());
    let revoke = world.apply(MemberAction::Revoke(p())).await;
    assert_eq!(revoke, Ok(true));
    given_micros(&world, 5 * SECOND, p(), AclKind::Admit, x());
    grant_p(&world).await;
    given_micros(&world, unix_micros(), b(), AclKind::Revoke, p());
    world.refresh().await;
    grant_p(&world).await;
    assert!(!world.ledger().is_member(&x()));
    assert!(world.ledger().is_member(&outsider()));
}
