//! The pass that writes the missing freezes (`freeze_confirm.rs`): when it writes, what it writes,
//! and what it leaves alone.

use std::sync::Arc;
use std::time::{Duration, Instant};

use super::freeze_tests::{frozen, spied};
use super::support::*;
use crate::members::access::actions::MemberAction;
use crate::members::access::freeze::{freeze_key, Decision, FREEZE_PREFIX};
use crate::members::access::freeze_confirm::{confirm, Waits, SETTLE};
use crate::members::access::record::{revoke_key, AclKind, RECORD_TIME_END_MICROS};
use crate::members::access::runtime::Access;
use crate::members::access::write_spy::{Write, WriteSpy};
use crate::transport::net::contract::{pid, secret};
use crate::transport::net::mem::{MemReplica, MemSyncNet};
use crate::transport::net::sync_backend::{SyncCtx, REPLICA_DOMAINS, REPLICA_NET};
use crate::transport::net::{NetResult, Replica};

const SECOND: Duration = Duration::from_secs(1);
pub(super) async fn pass(world: &World, waits: &mut Waits, at: Instant) -> NetResult<()> {
    pass_of(&world.access, waits, at).await
}

async fn pass_of(access: &Access, waits: &mut Waits, at: Instant) -> NetResult<()> {
    access.refresh().await.unwrap();
    let v = access.view.verdicts().unwrap();
    let answer = confirm(access, &v, waits, at).await;
    access.refresh().await.unwrap();
    answer
}

/// A pass, a reconciliation and a pass after the wait.
pub(super) async fn settle(world: &World) {
    let (mut waits, start) = (Waits::default(), Instant::now());
    pass(world, &mut waits, start).await.unwrap();
    waits.note_sync(pid(200));
    pass(world, &mut waits, start + SETTLE).await.unwrap();
}

async fn freezes(world: &World) -> usize {
    world.shared.scan(FREEZE_PREFIX).await.unwrap().len()
}

/// The creator and the administrator that left at second 10.
fn with_a_departure() -> World {
    let world = setup(Seat::Root);
    world.given_administrator(other_admin());
    world.given_leave(10, other_admin());
    world
}

/// The administrator that gave the role up at second 10.
pub(super) fn with_a_given_up_role() -> World {
    let world = setup(Seat::Root);
    let a = other_admin();
    world.given_administrator(a);
    world.given_record(10, a, AclKind::Revoke, a);
    world
}

#[tokio::test]
async fn a_missing_freeze_waits_for_time_and_a_reconciliation() {
    let world = with_a_departure();
    let (mut waits, start) = (Waits::default(), Instant::now());
    // a reconciliation before the pass saw the loss does not count
    waits.note_sync(pid(200));
    pass(&world, &mut waits, start).await.unwrap();
    pass(&world, &mut waits, start + SETTLE).await.unwrap();
    assert_eq!(freezes(&world).await, 0);
    waits.note_sync(pid(200));
    pass(&world, &mut waits, start + SETTLE - SECOND)
        .await
        .unwrap();
    assert_eq!(freezes(&world).await, 0);
    pass(&world, &mut waits, start + SETTLE).await.unwrap();
    assert_eq!(freezes(&world).await, 1);
}

#[tokio::test]
async fn a_role_that_returns_starts_the_wait_again() {
    let world = setup(Seat::Root);
    let (a, b) = (other_admin(), pid(5));
    world.given_administrator(a);
    world.given_administrator(b);
    world.given_record(10, b, AclKind::Revoke, a);
    let (mut waits, start) = (Waits::default(), Instant::now());
    pass(&world, &mut waits, start).await.unwrap();
    waits.note_sync(pid(200));
    world.given_grant(20, b, a);
    pass(&world, &mut waits, start + SECOND).await.unwrap();
    world.given_record(30, b, AclKind::Revoke, a);
    pass(&world, &mut waits, start + SETTLE).await.unwrap();
    waits.note_sync(pid(200));
    pass(&world, &mut waits, start + SETTLE + SECOND)
        .await
        .unwrap();
    assert_eq!(freezes(&world).await, 0);
}

#[tokio::test]
async fn an_admin_that_left_is_frozen() {
    let world = with_a_departure();
    settle(&world).await;
    let freeze = frozen(&world, other_admin());
    assert_eq!(freeze.by, world.me);
    assert!(freeze.at_micros > 10_000_000);
}

#[tokio::test]
async fn a_role_taken_by_another_admin_is_frozen() {
    let world = setup(Seat::Root);
    let (a, b) = (other_admin(), pid(5));
    world.given_administrator(a);
    world.given_administrator(b);
    world.given_admit(10, a, outsider());
    world.given_record(20, b, AclKind::Revoke, a);
    settle(&world).await;
    let freeze = frozen(&world, a);
    assert_eq!((freeze.by, freeze.at_micros), (world.me, 20_000_000));
    let decision = Decision {
        ts_micros: 10_000_000,
        kind: AclKind::Admit,
        subject: outsider(),
    };
    assert_eq!(freeze.items, [decision]);
}

#[tokio::test]
async fn the_creator_does_not_freeze_a_plain_member() {
    let world = setup(Seat::Root);
    world.given_administrator(other_admin());
    world.given_exclude(10, other_admin(), member());
    settle(&world).await;
    assert_eq!(freezes(&world).await, 0);
}

#[tokio::test]
async fn another_admin_writes_no_missing_freeze() {
    let world = setup(Seat::Admin);
    world.given_administrator(other_admin());
    world.given_leave(10, other_admin());
    settle(&world).await;
    assert_eq!(freezes(&world).await, 0);
}

#[tokio::test]
async fn a_closed_network_gets_no_freeze() {
    let world = with_a_departure();
    world.given_record(30, world.me, AclKind::Close, world.me);
    settle(&world).await;
    assert!(world.ledger().closed.is_some());
    assert_eq!(freezes(&world).await, 0);
}

#[tokio::test]
async fn a_creator_that_left_writes_nothing() {
    let world = with_a_departure();
    world.given_administrator(pid(5));
    world.given_leave(30, world.me);
    settle(&world).await;
    assert_eq!(freezes(&world).await, 0);
}

#[tokio::test]
async fn a_second_pass_writes_nothing() {
    let mut world = with_a_given_up_role();
    let spy = spied(&mut world);
    settle(&world).await;
    let written = spy.writes();
    assert_eq!(written.len(), 2);
    settle(&world).await;
    assert_eq!(spy.writes(), written);
}

/// The other administrator as its own node, over its own replica.
fn second_node(root: &World) -> (Access, Arc<MemReplica>, impl Sized) {
    let net = MemSyncNet::new();
    let node = secret(4);
    let ctx = SyncCtx {
        secret: node.clone(),
        network_seed: [9; 32],
        store_dir: None,
    };
    let backend = net.backend(ctx);
    let shared = backend.replica_mem(REPLICA_NET).unwrap();
    let own = backend.replica_mem(REPLICA_DOMAINS).unwrap();
    let members = crate::members::membership::Members::with_access(
        crate::members::access::view::AccessView::pending(),
    );
    let access = Access::from_parts(node.peer_id(), shared.clone(), own, members, root.root);
    (access, shared, (net, backend))
}

#[tokio::test]
async fn two_nodes_settle() {
    let world = with_a_given_up_role();
    world.given_administrator(pid(5));
    world.given_leave(20, pid(5));
    let (other, replica, _keep) = second_node(&world);
    let mut counts = Vec::new();
    for _ in 0..5 {
        for e in world.shared_entries().await {
            replica.put_raw(e);
        }
        for e in replica.scan(b"").await.unwrap() {
            world.shared.put_raw(e);
        }
        settle(&world).await;
        let (mut waits, start) = (Waits::default(), Instant::now());
        pass_of(&other, &mut waits, start).await.unwrap();
        waits.note_sync(pid(200));
        pass_of(&other, &mut waits, start + SETTLE).await.unwrap();
        counts.push(world.shared_entries().await.len());
    }
    assert!(counts.iter().all(|n| *n == counts[0]), "{counts:?}");
}

async fn half_written() -> (World, Arc<WriteSpy>, Waits, Instant) {
    let mut world = with_a_given_up_role();
    let spy = spied(&mut world);
    spy.refuse(b"acl/unadmin/");
    let (mut waits, start) = (Waits::default(), Instant::now());
    pass(&world, &mut waits, start).await.unwrap();
    waits.note_sync(pid(200));
    let answer = pass(&world, &mut waits, start + SETTLE).await;
    assert!(answer.is_err(), "{answer:?}");
    (world, spy, waits, start + SETTLE)
}

#[tokio::test]
async fn a_repeated_write_waits_again() {
    let (world, spy, mut waits, at) = half_written().await;
    let done = spy.writes();
    spy.allow();
    pass(&world, &mut waits, at + SECOND).await.unwrap();
    waits.note_sync(pid(200));
    pass(&world, &mut waits, at + SECOND + SECOND)
        .await
        .unwrap();
    let after = spy.writes();
    // The half freeze is idle and may go; nothing new is written before the wait is over.
    let new = after[done.len()..].iter().filter(|w| w.0 != Write::Del);
    assert_eq!(new.count(), 0, "{after:?}");
}

#[tokio::test]
async fn a_failed_revoke_is_written_by_a_later_pass() {
    let (world, spy, ..) = half_written().await;
    spy.allow();
    settle(&world).await;
    let a = other_admin();
    assert!(world.live_of(world.me, &revoke_key(&a)).await.is_some());
    assert_eq!(frozen(&world, a).by, world.me);
}

/// `a` got the role from `z`, decided at `decided`, and the creator excluded `z`.
pub(super) fn with_a_voided_grant(decided: u64) -> World {
    let world = setup(Seat::Root);
    let (a, z) = (other_admin(), pid(5));
    world.given_administrator(z);
    world.given_admit(1, world.root, a);
    world.given_grant(3, z, a);
    given_micros(&world, decided, a, AclKind::Admit, outsider());
    world.given_exclude(20, world.root, z);
    world
}

#[tokio::test]
async fn a_decision_dated_ahead_does_not_stop_the_freeze() {
    let world = with_a_voided_grant(RECORD_TIME_END_MICROS - 1);
    settle(&world).await;
    let freeze = frozen(&world, other_admin());
    assert_eq!(freeze.at_micros, RECORD_TIME_END_MICROS - 1);
}

#[tokio::test]
async fn a_partial_own_freeze_is_not_withdrawn() {
    // given: the freeze of 91 decisions, and its second part is not here
    let mut world = setup(Seat::Root);
    let (a, b, c) = (other_admin(), pid(5), pid(6));
    for n in [a, b, c] {
        world.given_administrator(n);
    }
    (20..111).for_each(|n| world.given_admit(10, a, pid(n)));
    world.given_record(20, b, AclKind::Revoke, a);
    settle(&world).await;
    world.shared.del_own(&freeze_key(&a, 1)).await.unwrap();
    let first = world.live_of(world.me, &freeze_key(&a, 0)).await;
    assert!(first.is_some());
    // when: another node loses the role, then a pass after a reconciliation
    let spy = spied(&mut world);
    assert_eq!(world.apply(MemberAction::Revoke(c)).await, Ok(true));
    let (mut waits, start) = (Waits::default(), Instant::now());
    pass(&world, &mut waits, start).await.unwrap();
    waits.note_sync(pid(200));
    pass(&world, &mut waits, start + SECOND).await.unwrap();
    // then
    assert_eq!(world.live_of(world.me, &freeze_key(&a, 0)).await, first);
    assert!(!spy.keys().contains(&freeze_key(&a, 0)));
}
