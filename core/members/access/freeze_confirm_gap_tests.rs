//! The edges of the freezes after a lost role: the time of a later exclusion, records that are not
//! own ones, a freeze that an action drops, and writes that fail.

use std::time::Instant;

use bytes::Bytes;

use super::confirm_tests::{pass, settle, with_a_given_up_role, with_a_voided_grant};
use super::forgery_tests::{apply, forge, frozen_by_an_action, holds, lost_role};
use super::freeze_tests::{frozen, spied};
use super::support::*;
use crate::clock::unix_micros;
use crate::members::access::actions::MemberAction;
use crate::members::access::freeze::{encode_parts, freeze_key, Freeze};
use crate::members::access::freeze_confirm::{Waits, SETTLE};
use crate::members::access::record::{exclude_key, revoke_key, AclKind, RECORD_TIME_END_MICROS};
use crate::transport::net::contract::pid;
use crate::transport::net::{PeerId, Replica, ReplicaEntry};

async fn exclusion_time(world: &World, p: PeerId) -> u64 {
    let entry = world.live_of(world.me, &exclude_key(&p)).await;
    entry.expect("the exclusion").ts_micros
}

fn dated_ahead(world: &World, a: PeerId) {
    let end = RECORD_TIME_END_MICROS - 1;
    given_micros(world, end, a, AclKind::Admit, outsider());
}

#[tokio::test]
async fn an_exclusion_of_a_former_admin_is_not_moved_ahead() {
    // the freeze is written before the exclusion
    let (world, [a, ..]) = lost_role();
    dated_ahead(&world, a);
    apply(&world, MemberAction::Exclude(a, None)).await;
    apply(&world, MemberAction::Unexclude(a)).await;
    apply(&world, MemberAction::Exclude(a, None)).await;
    assert!(!world.ledger().is_member(&a));
    assert!(exclusion_time(&world, a).await < RECORD_TIME_END_MICROS - 1);
    // the freeze is there already
    let world = with_a_given_up_role();
    let a = other_admin();
    dated_ahead(&world, a);
    settle(&world).await;
    apply(&world, MemberAction::Exclude(a, None)).await;
    assert!(exclusion_time(&world, a).await < RECORD_TIME_END_MICROS - 1);
}

#[tokio::test]
async fn a_freeze_held_only_by_the_exclusion_gets_its_own_cause() {
    let (world, [a, _, s, x]) = lost_role();
    apply(&world, MemberAction::Exclude(a, None)).await;
    world.shared.del_own(&revoke_key(&a)).await.unwrap();
    settle(&world).await;
    assert!(world.live_of(world.me, &revoke_key(&a)).await.is_some());
    forge(&world, a, s, x);
    apply(&world, MemberAction::Unexclude(a)).await;
    holds(&world, a, s, x);
}

#[tokio::test]
async fn a_freeze_of_another_author_is_not_an_own_one() {
    let world = setup(Seat::Root);
    let a = other_admin();
    world.given_administrator(a);
    world.given_leave(10, a);
    world.refresh().await;
    let decisions = world.ledger().standing.decisions.get(&a).cloned();
    let freeze = Freeze {
        author: pid(5),
        subject: a,
        by: a,
        at_micros: 10_000_000,
        items: decisions.unwrap_or_default(),
    };
    world.shared.put_raw(ReplicaEntry {
        author: pid(5),
        key: freeze_key(&a, 0),
        value: Bytes::from(encode_parts(&freeze, |_| true).parts.remove(0)),
        ts_micros: unix_micros(),
    });
    settle(&world).await;
    assert!(world.live_of(world.me, &freeze_key(&a, 0)).await.is_some());
    assert_eq!(frozen(&world, a).author, world.me);
}

#[tokio::test]
async fn a_freeze_dropped_by_an_action_is_written_at_once() {
    let (world, [a, b, ..]) = lost_role();
    let d = pid(7);
    world.given_administrator(d);
    frozen_by_an_action(&world, a).await;
    world.given_exclude(40, d, a);
    world.refresh().await;
    assert_eq!(frozen(&world, a).by, b);
    apply(&world, MemberAction::Exclude(b, None)).await;
    assert_eq!(frozen(&world, a).by, d);
}

#[tokio::test]
async fn a_freeze_without_its_revocation_gets_it_again() {
    let world = with_a_voided_grant(10_000_000);
    let a = other_admin();
    settle(&world).await;
    world.shared.del_own(&revoke_key(&a)).await.unwrap();
    settle(&world).await;
    assert!(world.live_of(world.me, &revoke_key(&a)).await.is_some());
}

#[tokio::test]
async fn a_failed_write_does_not_stop_the_other_freezes() {
    let mut world = setup(Seat::Root);
    let (a, b) = (other_admin(), pid(5));
    for n in [a, b] {
        world.given_administrator(n);
        world.given_leave(10, n);
    }
    let (first, second) = (a.min(b), a.max(b));
    spied(&mut world).refuse(&freeze_key(&first, 0));
    let (mut waits, start) = (Waits::default(), Instant::now());
    pass(&world, &mut waits, start).await.unwrap();
    waits.note_sync(pid(200));
    let answer = pass(&world, &mut waits, start + SETTLE).await;
    assert!(answer.is_err(), "{answer:?}");
    let written = world.live_of(world.me, &freeze_key(&second, 0)).await;
    assert!(written.is_some());
}
