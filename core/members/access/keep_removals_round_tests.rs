//! Scenes in which a late copy, an early cause of a freeze or an own record that is not counted
//! would change the list.

use bytes::Bytes;

use super::confirm_tests::pass;
use super::freeze_scene_tests::roster_now;
use super::freeze_tests::spied;
use super::keep_removals_scene_tests::*;
use super::support::*;
use crate::members::access::actions::{ActionRefusal, MemberAction};
use crate::members::access::freeze::{encode_parts, freeze_key, Decision, Freeze};
use crate::members::access::freeze_confirm::{Waits, SETTLE};
use crate::members::access::keep_removals::keep_removals;
use crate::members::access::record::{exclude_key, tally_input, AclKind, RECORD_TIME_END_MICROS};
use crate::members::access::write_spy::Write;
use crate::transport::net::contract::pid;
use crate::transport::net::{PeerId, ReplicaEntry};

const SECOND: u64 = 1_000_000;

fn z() -> PeerId {
    pid(6)
}

/// The creator or another admin `me`, the member, and the given admins.
fn admins(seat: Seat, nodes: &[PeerId]) -> World {
    let world = setup(seat);
    for node in nodes {
        world.given_administrator(*node);
    }
    world
}

fn given_takeback(world: &World, at: u64, subject: PeerId) {
    world.shared.put_raw(ReplicaEntry {
        author: world.me,
        key: exclude_key(&subject),
        value: Bytes::new(),
        ts_micros: at * SECOND,
    });
}

#[tokio::test]
async fn a_copy_does_not_exclude_a_node_that_is_back() {
    // given: P removed Z, B admitted it again, `me` removed it and took that back
    let world = admins(Seat::Root, &[other_admin(), second_admin(), z()]);
    world.given_admit(1, world.me, q());
    world.given_grant(3, z(), q());
    world.given_exclude(5, other_admin(), z());
    world.given_admit(6, second_admin(), z());
    world.given_exclude(10, world.me, z());
    given_takeback(&world, 20, z());
    // when
    remove_and_return(&world).await;
    // then
    let ledger = world.ledger();
    assert!(ledger.is_member(&z()));
    assert!(!ledger.is_admin(&z()));
    assert!(!ledger.is_admin(&q()));
}

#[tokio::test]
async fn a_copy_does_not_take_a_role_that_is_back() {
    // given: P took the role of Z, B gave it back, `me` took it and gave it back
    let world = admins(Seat::Root, &[other_admin(), second_admin(), z()]);
    world.given_record(5, other_admin(), AclKind::Revoke, z());
    world.given_grant(6, second_admin(), z());
    world.given_record(10, world.me, AclKind::Revoke, z());
    world.given_grant(20, world.me, z());
    // when
    take_and_return_the_role(&world, 30).await;
    // then
    assert!(world.ledger().is_admin(&z()));
}

#[tokio::test]
async fn a_copy_after_the_own_role_does_not_exclude_a_node_that_is_back() {
    // given: `me` is not the creator and got its role after B admitted Z again
    let world = admins(Seat::Admin, &[second_admin(), z()]);
    world.given_admit(1, world.root, other_admin());
    world.given_grant(3, world.me, other_admin());
    world.given_exclude(5, other_admin(), z());
    world.given_admit(6, second_admin(), z());
    world.given_record(9, second_admin(), AclKind::Revoke, world.me);
    world.given_grant(10, second_admin(), world.me);
    // when
    take_and_return_the_role(&world, 11).await;
    // then
    assert!(world.ledger().is_member(&z()));
}

/// The pass of the creator, twice, with the wait between them over.
async fn creator_passes(world: &World) {
    let (mut waits, mut now) = (Waits::default(), std::time::Instant::now());
    pass(world, &mut waits, now).await.unwrap();
    waits.note_sync(pid(200));
    now += SETTLE;
    pass(world, &mut waits, now).await.unwrap();
    world.refresh().await;
}

/// `me` removed Z, B admitted it and gave it a role, P took the role, and the creator froze Z.
async fn removed_before_the_last_role() -> World {
    let world = admins(Seat::Root, &[other_admin(), second_admin()]);
    given_micros(&world, 2_500_000, world.me, AclKind::Exclude, z());
    world.given_admit(3, second_admin(), z());
    world.given_grant(4, second_admin(), z());
    world.given_record(5, other_admin(), AclKind::Revoke, z());
    creator_passes(&world).await;
    world
}

#[tokio::test]
async fn a_moved_freeze_names_a_removal_of_the_last_role() {
    let world = removed_before_the_last_role().await;
    let by = world.ledger().standing.frozen.get(&z()).map(|f| f.by);
    assert_eq!(by, Some(other_admin()));
    // when
    take_and_return_the_role(&world, 10).await;
    let before = roster_now(&world).await;
    given_micros(&world, 4_500_000, z(), AclKind::Exclude, member());
    // then
    let frozen = world.ledger().standing.frozen.get(&z()).cloned();
    assert_eq!(frozen.map(|f| f.at_micros), Some(5 * SECOND));
    assert_eq!(roster_now(&world).await, before);
}

/// An invite writes no freeze after the admission, so the moved one must be right by itself.
#[tokio::test]
async fn the_moved_freeze_is_in_force_without_a_later_write() {
    let world = removed_before_the_last_role().await;
    world.given_record(10, second_admin(), AclKind::Revoke, other_admin());
    // when
    let (r, p) = (&*world.shared, other_admin());
    let kept = keep_removals(r, world.root, AclKind::Grant, p, 0).await;
    // then
    assert!(kept.unwrap());
    let entries = world.shared_entries().await;
    let (input, _) = tally_input(world.root, world.me, &entries);
    let written = input.freezes.iter().find(|f| f.subject == z());
    let cause = written.map(|f| (f.by, f.at_micros));
    assert_eq!(cause, Some((world.me, 5 * SECOND)));
}

#[tokio::test]
async fn a_moved_freeze_drops_the_later_decisions() {
    let world = admins(Seat::Root, &[other_admin(), second_admin(), z()]);
    world.given_record(5, other_admin(), AclKind::Revoke, z());
    let decision = |at: u64| Decision {
        ts_micros: at * SECOND,
        kind: AclKind::Admit,
        subject: pid(10),
    };
    let freeze = Freeze {
        author: world.me,
        subject: z(),
        by: other_admin(),
        at_micros: 5 * SECOND,
        items: vec![decision(4), decision(6)],
    };
    let parts = encode_parts(&freeze, |_| true).parts;
    for (part, value) in (0..).zip(parts) {
        world.shared.put_raw(ReplicaEntry {
            author: world.me,
            key: freeze_key(&z(), part),
            value: Bytes::from(value),
            ts_micros: 6 * SECOND,
        });
    }
    world.refresh().await;
    take_and_return_the_role(&world, 10).await;
    let frozen = world.ledger().standing.frozen[&z()].clone();
    assert_eq!(frozen.by, world.me);
    assert_eq!(frozen.items, vec![decision(4)]);
}

#[tokio::test]
async fn a_copy_has_the_time_from_which_the_node_is_out() {
    // given: P and then a node that P made an admin removed Z, and Z wrote between them
    let world = admins(Seat::Root, &[other_admin(), second_admin(), z()]);
    world.given_admit(1, world.me, q());
    world.given_grant(3, other_admin(), q());
    world.given_exclude(5, other_admin(), z());
    world.given_exclude(6, z(), member());
    world.given_exclude(8, q(), z());
    take_and_return_the_role(&world, 10).await;
    let ledger = world.ledger();
    assert_eq!(ledger.excluded[&z()].at_micros, 5 * SECOND);
    assert!(ledger.is_member(&member()));
}

#[tokio::test]
async fn a_copy_of_a_removal_after_a_new_admission_keeps_its_time() {
    // given: P removed Z, B admitted it again, and a node that P made an admin removed it
    let world = admins(Seat::Root, &[other_admin(), second_admin(), z()]);
    world.given_admit(1, world.me, q());
    world.given_grant(3, other_admin(), q());
    world.given_exclude(5, other_admin(), z());
    world.given_admit(6, second_admin(), z());
    world.given_exclude(8, q(), z());
    take_and_return_the_role(&world, 10).await;
    assert_eq!(world.ledger().excluded[&z()].at_micros, 8 * SECOND);
}

#[tokio::test]
async fn an_own_record_at_the_end_of_record_time_stops_the_return() {
    let mut world = admins(Seat::Root, &[other_admin()]);
    world.given_exclude(5, other_admin(), member());
    let act = MemberAction::Exclude(other_admin(), None);
    assert_eq!(world.apply(act).await, Ok(true));
    let end = RECORD_TIME_END_MICROS;
    given_micros(&world, end, world.me, AclKind::Exclude, member());
    let spy = spied(&mut world);
    let result = world.apply(MemberAction::Admit(other_admin())).await;
    assert_eq!(result, Err(ActionRefusal::NoEffect));
    assert_eq!(spy.writes(), Vec::<(Write, Vec<u8>)>::new());
}
