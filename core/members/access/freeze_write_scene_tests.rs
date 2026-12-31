//! Scenes of the freezes that the creator writes: what a former admin can change afterwards, a
//! removal that stops half way, and a node that gets its role again.

use std::collections::BTreeSet;
use std::sync::Arc;

use bytes::Bytes;

use super::freeze_tests::{frozen, spied};
use super::support::*;
use crate::clock::unix_micros;
use crate::members::access::actions::{ActionRefusal, MemberAction};
use crate::members::access::freeze::{encode_parts, freeze_key, Freeze};
use crate::members::access::record::{exclude_key, AclKind, RECORD_TIME_END_MICROS};
use crate::members::access::tally::Ledger;
use crate::members::access::write_spy::{Write, WriteSpy};
use crate::transport::net::contract::pid;
use crate::transport::net::{PeerId, Replica, ReplicaEntry};

/// Members that were admitted, excluded nodes and admins.
pub(super) type Roster = (BTreeSet<PeerId>, BTreeSet<PeerId>, BTreeSet<PeerId>);

pub(super) fn roster(l: &Ledger) -> Roster {
    let excluded = l.excluded.keys().copied().collect();
    (l.admitted.clone(), excluded, l.admins.clone())
}

pub(super) async fn roster_now(world: &World) -> Roster {
    world.refresh().await;
    roster(&world.ledger())
}

/// A later withdrawal of the own record of `author`.
pub(super) fn take_back(world: &World, author: PeerId, key: Vec<u8>) {
    world.shared.put_raw(ReplicaEntry {
        author,
        key,
        value: Bytes::new(),
        ts_micros: unix_micros(),
    });
}

/// The administrator, which excluded the member at second 3.
fn with_an_exclusion() -> World {
    let world = setup(Seat::Root);
    world.given_administrator(other_admin());
    world.given_exclude(3, other_admin(), member());
    world
}

/// The administrator takes its exclusion back and dates an admission of the outsider back.
async fn rewrite(world: &World) {
    take_back(world, other_admin(), exclude_key(&member()));
    world.given_admit(3, other_admin(), outsider());
}

async fn rewrites_do_not_count(act: MemberAction) {
    let world = with_an_exclusion();
    assert_eq!(world.apply(act).await, Ok(true));
    let before = roster_now(&world).await;
    rewrite(&world).await;
    assert_eq!(roster_now(&world).await, before);
}

#[tokio::test]
async fn records_after_the_revoke_do_not_count() {
    rewrites_do_not_count(MemberAction::Revoke(other_admin())).await;
}

#[tokio::test]
async fn records_after_the_exclusion_do_not_count() {
    rewrites_do_not_count(MemberAction::Exclude(other_admin(), None)).await;
}

pub(super) fn decides_now(world: &World) {
    world_admits(world, other_admin(), outsider());
}

fn world_admits(world: &World, author: PeerId, subject: PeerId) {
    given_micros(world, unix_micros(), author, AclKind::Admit, subject);
}

fn holds_the_new_decision(world: &World) -> bool {
    let items = frozen(world, other_admin()).items;
    items.iter().any(|d| d.subject == outsider())
}

/// The freeze is written and the revocation fails; then the administrator decides once more.
async fn half_removed() -> (World, Arc<WriteSpy>) {
    let mut world = setup(Seat::Root);
    world.given_administrator(other_admin());
    let spy = spied(&mut world);
    spy.refuse(b"acl/unadmin/");
    let result = world.apply(MemberAction::Revoke(other_admin())).await;
    assert!(matches!(result, Err(ActionRefusal::Write(_))), "{result:?}");
    decides_now(&world);
    world.refresh().await;
    spy.allow();
    (world, spy)
}

#[tokio::test]
async fn failed_revoke_leaves_the_admin_in_force() {
    let (world, _) = half_removed().await;
    assert!(world.ledger().is_admin(&other_admin()));
    assert!(world.ledger().is_member(&outsider()));
    let act = MemberAction::Revoke(other_admin());
    assert_eq!(world.apply(act).await, Ok(true));
    assert!(!world.ledger().is_admin(&other_admin()));
    assert!(holds_the_new_decision(&world));
}

#[tokio::test]
async fn a_new_removal_renews_a_left_over_freeze() {
    let (world, spy) = half_removed().await;
    let done = spy.writes().len();
    let act = MemberAction::Exclude(other_admin(), None);
    assert_eq!(world.apply(act).await, Ok(true));
    assert!(holds_the_new_decision(&world));
    let part = (Write::Set, freeze_key(&other_admin(), 0));
    let removal = (Write::SetAfter, exclude_key(&other_admin()));
    assert_eq!(spy.writes()[done..], [part, removal]);
}

/// An own freeze about `subject` with no decisions.
async fn put_freeze(world: &World, subject: PeerId, by: PeerId, at_micros: u64) {
    let freeze = Freeze {
        author: world.me,
        subject,
        by,
        at_micros,
        items: Vec::new(),
    };
    let part = encode_parts(&freeze, |_| true).parts.remove(0);
    let key = freeze_key(&subject, 0);
    world.shared.set_own(&key, part.into()).await.unwrap();
}

#[tokio::test]
async fn a_left_over_freeze_of_a_node_without_the_role_is_renewed() {
    let mut world = setup(Seat::Root);
    put_freeze(&world, member(), world.me, 1_000).await;
    let spy = spied(&mut world);
    let act = MemberAction::Exclude(member(), None);
    assert_eq!(world.apply(act).await, Ok(true));
    let keys = [freeze_key(&member(), 0), exclude_key(&member())];
    assert_eq!(spy.keys(), keys);
    assert!(frozen(&world, member()).at_micros > 1_000);
}

async fn the_return_restores_the_force(remove: MemberAction, back: MemberAction) {
    let world = setup(Seat::Root);
    world.given_administrator(other_admin());
    assert_eq!(world.apply(remove).await, Ok(true));
    world.apply(back).await.expect("the return");
    assert!(world.ledger().standing.frozen.is_empty());
    decides_now(&world);
    world.refresh().await;
    assert!(world.ledger().is_member(&outsider()));
}

#[tokio::test]
async fn role_given_again_restores_the_force() {
    let a = other_admin();
    the_return_restores_the_force(MemberAction::Revoke(a), MemberAction::Grant(a)).await;
}

#[tokio::test]
async fn unexclude_restores_the_force() {
    let a = other_admin();
    let remove = MemberAction::Exclude(a, None);
    the_return_restores_the_force(remove, MemberAction::Unexclude(a)).await;
}

#[tokio::test]
async fn excluding_a_frozen_node_keeps_its_freeze() {
    // given: the administrator lost the role
    let world = with_an_exclusion();
    let a = other_admin();
    assert_eq!(world.apply(MemberAction::Revoke(a)).await, Ok(true));
    let first = world.live_of(world.me, &freeze_key(&a, 0)).await;
    // when
    let act = MemberAction::Exclude(a, None);
    assert_eq!(world.apply(act).await, Ok(true));
    // then
    assert_eq!(world.live_of(world.me, &freeze_key(&a, 0)).await, first);
    world.apply(MemberAction::Unexclude(a)).await.unwrap();
    let before = roster_now(&world).await;
    assert!(world.ledger().standing.frozen.contains_key(&a));
    rewrite(&world).await;
    assert_eq!(roster_now(&world).await, before);
}

#[tokio::test]
async fn a_freeze_that_names_another_remover_is_renewed() {
    // given: another administrator took the role, and the own freeze names it
    let world = setup(Seat::Root);
    let (a, b) = (other_admin(), pid(5));
    world.given_administrator(a);
    world.given_administrator(b);
    world.given_record(3, b, AclKind::Revoke, a);
    put_freeze(&world, a, b, 3_000_000).await;
    world.refresh().await;
    assert_eq!(frozen(&world, a).by, b);
    // when
    let act = MemberAction::Exclude(a, None);
    assert_eq!(world.apply(act).await, Ok(true));
    // then
    assert_eq!(frozen(&world, a).by, world.me);
}

/// A and D lost the role, B gave it back to A, and A excluded the member.
pub(super) async fn regranted() -> World {
    let world = setup(Seat::Root);
    let (a, b, d) = (other_admin(), pid(5), pid(6));
    for n in [a, b, d] {
        world.given_administrator(n);
    }
    assert_eq!(world.apply(MemberAction::Revoke(d)).await, Ok(true));
    assert_eq!(world.apply(MemberAction::Revoke(a)).await, Ok(true));
    given_micros(&world, unix_micros(), b, AclKind::Grant, a);
    given_micros(&world, unix_micros(), a, AclKind::Exclude, member());
    world.refresh().await;
    assert!(world.ledger().is_admin(&a));
    assert!(!world.ledger().is_member(&member()));
    world
}

#[tokio::test]
async fn a_freeze_of_a_node_that_is_an_admin_again_is_withdrawn() {
    let mut world = regranted().await;
    let spy = spied(&mut world);
    let act = MemberAction::Exclude(pid(5), None);
    assert_eq!(world.apply(act).await, Ok(true));
    assert!(!world.ledger().is_member(&member()));
    // The idle freeze goes first; the removal makes the node lose the role again, so a new one follows.
    let key = freeze_key(&other_admin(), 0);
    let of_key: Vec<Write> = spy
        .writes()
        .into_iter()
        .filter(|(_, k)| *k == key)
        .map(|(kind, _)| kind)
        .collect();
    assert_eq!(of_key, [Write::Del, Write::Set]);
    let third = freeze_key(&pid(6), 0);
    assert!(world.live_of(world.me, &third).await.is_some());
}

#[tokio::test]
async fn a_failed_withdrawal_stops_the_removal() {
    let mut world = regranted().await;
    spied(&mut world).refuse(&freeze_key(&other_admin(), 0));
    let result = world.apply(MemberAction::Exclude(pid(5), None)).await;
    assert!(matches!(result, Err(ActionRefusal::Write(_))), "{result:?}");
    assert_eq!(world.live_of(world.me, &exclude_key(&pid(5))).await, None);
}

/// The administrator has a record about it that `z` dated far ahead.
async fn dated_ahead(kind: AclKind, act: MemberAction) -> World {
    let world = setup(Seat::Root);
    let (a, z) = (other_admin(), pid(5));
    world.given_administrator(a);
    world.given_admit(1, world.root, z);
    match kind {
        AclKind::Grant => world.given_grant(3, a, z),
        _ => world.given_grant(3, world.root, z),
    }
    let ahead = RECORD_TIME_END_MICROS - 1_000;
    given_micros(&world, ahead, z, kind, a);
    assert_eq!(world.apply(act).await, Ok(true));
    assert!(!world.ledger().is_admin(&a));
    let before = roster_now(&world).await;
    decides_now(&world);
    assert_eq!(roster_now(&world).await, before);
    world
}

#[tokio::test]
async fn a_grant_dated_ahead_does_not_hold_the_role() {
    let a = other_admin();
    let world = dated_ahead(AclKind::Grant, MemberAction::Revoke(a)).await;
    let written = world.live_ts(&freeze_key(&a, 0)).await;
    assert!(written < Some(RECORD_TIME_END_MICROS - 1_000));
    assert!(frozen(&world, a).at_micros >= RECORD_TIME_END_MICROS - 1_000);
    let world = dated_ahead(AclKind::Admit, MemberAction::Exclude(a, None)).await;
    assert!(!world.ledger().is_member(&a));
}
