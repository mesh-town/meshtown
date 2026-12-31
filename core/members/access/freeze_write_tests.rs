//! Tests of what the creator writes before a removal (`freeze_write.rs`): the order of the writes,
//! the cases with no freeze, the failures and the choice of the decisions in effect.

use std::sync::Arc;

use super::support::*;
use crate::members::access::actions::{ActionRefusal, MemberAction};
use crate::members::access::failing_scan::FailingScan;
use crate::members::access::freeze::FREEZE_PREFIX;
use crate::members::access::freeze::{collect, decode_part, freeze_key, Decision, Freeze};
use crate::members::access::freeze_write::{freeze_first, in_effect};
use crate::members::access::record::{exclude_key, revoke_key, AclKind};
use crate::members::access::tally::{Exclusion, Ledger};
use crate::members::access::view::Verdicts;
use crate::members::access::write_spy::{Write, WriteSpy};
use crate::transport::net::contract::pid;
use crate::transport::net::{NodeSecret, PeerId, Replica};

pub(super) fn spied(world: &mut World) -> Arc<WriteSpy> {
    let spy = Arc::new(WriteSpy::new(world.shared.clone()));
    world.access.shared = spy.clone();
    spy
}

/// The freeze about `p` in force now.
pub(super) fn frozen(world: &World, p: PeerId) -> Freeze {
    let ledger = world.ledger();
    ledger.standing.frozen.get(&p).expect("a freeze").clone()
}

async fn freeze_entries(world: &World) -> usize {
    world.shared.scan(FREEZE_PREFIX).await.unwrap().len()
}

/// The administrator with one decision: it admitted the outsider at second 10.
fn with_a_decision() -> World {
    let world = setup(Seat::Root);
    world.given_administrator(other_admin());
    world.given_admit(10, other_admin(), outsider());
    world
}

#[tokio::test]
async fn revoke_writes_the_freeze_before_the_revoke() {
    let a = other_admin();
    writes_the_freeze_before(MemberAction::Revoke(a), revoke_key(&a)).await;
}

#[tokio::test]
async fn exclude_writes_the_freeze_before_the_exclusion() {
    let a = other_admin();
    writes_the_freeze_before(MemberAction::Exclude(a, None), exclude_key(&a)).await;
}

async fn writes_the_freeze_before(act: MemberAction, removal: Vec<u8>) {
    // given
    let mut world = with_a_decision();
    let spy = spied(&mut world);
    // when
    assert_eq!(world.apply(act).await, Ok(true));
    // then
    let part = (Write::SetAfter, freeze_key(&other_admin(), 0));
    assert_eq!(spy.writes(), [part, (Write::SetAfter, removal.clone())]);
    let freeze = frozen(&world, other_admin());
    assert_eq!((freeze.author, freeze.by), (world.me, world.me));
    let decision = Decision {
        ts_micros: 10_000_000,
        kind: AclKind::Admit,
        subject: outsider(),
    };
    assert_eq!(freeze.items, [decision]);
    assert!(Some(freeze.at_micros) <= world.live_ts(&removal).await);
}

#[tokio::test]
async fn the_first_part_is_written_last() {
    // given: an administrator with more decisions than one part holds
    let mut world = setup(Seat::Root);
    let a = other_admin();
    world.given_administrator(a);
    (20..111).for_each(|n| world.given_admit(10, a, pid(n)));
    let spy = spied(&mut world);
    // when
    assert_eq!(world.apply(MemberAction::Revoke(a)).await, Ok(true));
    // then
    let keys = [freeze_key(&a, 1), freeze_key(&a, 0), revoke_key(&a)];
    assert_eq!(spy.keys(), keys);
    assert_eq!(frozen(&world, a).items.len(), 91);
}

#[tokio::test]
async fn a_removal_right_after_the_grant_is_frozen() {
    let world = setup(Seat::Root);
    assert_eq!(world.apply(MemberAction::Grant(member())).await, Ok(true));
    assert_eq!(world.apply(MemberAction::Revoke(member())).await, Ok(true));
    assert_eq!(frozen(&world, member()).by, world.me);
}

#[tokio::test]
async fn removal_of_a_plain_member_writes_no_freeze() {
    let world = setup(Seat::Root);
    let act = MemberAction::Exclude(member(), None);
    assert_eq!(world.apply(act).await, Ok(true));
    assert_eq!(freeze_entries(&world).await, 0);
}

#[tokio::test]
async fn another_admin_writes_no_freeze() {
    let a = other_admin();
    for act in [MemberAction::Revoke(a), MemberAction::Exclude(a, None)] {
        let world = setup(Seat::Admin);
        world.given_administrator(a);
        assert_eq!(world.apply(act).await, Ok(true));
        assert_eq!(freeze_entries(&world).await, 0);
    }
}

#[tokio::test]
async fn giving_up_the_own_role_writes_no_freeze() {
    let world = setup(Seat::Admin);
    let act = MemberAction::Revoke(world.me);
    assert_eq!(world.apply(act).await, Ok(true));
    assert_eq!(freeze_entries(&world).await, 0);
}

fn verdicts(world: &World, ledger: Ledger) -> Verdicts {
    Verdicts {
        me: world.me,
        ledger: Arc::new(ledger),
        blocks: Default::default(),
    }
}

#[tokio::test]
async fn the_creator_writes_no_freeze_of_itself() {
    let world = setup(Seat::Root);
    let mut ledger = Ledger::empty();
    ledger.standing.decisions.insert(world.me, Vec::new());
    let v = verdicts(&world, ledger);
    let answer = freeze_first(&world.access, &v, world.me, 7).await.unwrap();
    assert_eq!(answer, 7);
    assert_eq!(freeze_entries(&world).await, 0);
}

#[tokio::test]
async fn a_failed_freeze_stops_the_removal() {
    let a = other_admin();
    for act in [MemberAction::Revoke(a), MemberAction::Exclude(a, None)] {
        let mut world = with_a_decision();
        spied(&mut world).refuse(FREEZE_PREFIX);
        stops(&world, act.clone()).await;
        let mut world = with_a_decision();
        let failing = FailingScan::new(world.shared.clone(), FREEZE_PREFIX, 1);
        world.access.shared = Arc::new(failing);
        stops(&world, act).await;
    }
}

async fn stops(world: &World, act: MemberAction) {
    let before = world.shared_entries().await;
    let result = world.apply(act).await;
    assert!(matches!(result, Err(ActionRefusal::Write(_))), "{result:?}");
    assert_eq!(world.shared_entries().await, before);
}

fn numbered(n: u32) -> PeerId {
    let mut bytes = [200; 32];
    bytes[..4].copy_from_slice(&n.to_le_bytes());
    NodeSecret::from_bytes(&bytes).peer_id()
}

#[tokio::test]
async fn the_oldest_decision_in_effect_is_kept() {
    // given: one decision more than a freeze holds; only the oldest is in effect
    let world = setup(Seat::Root);
    let decision = |n: u32| Decision {
        ts_micros: u64::from(n),
        kind: AclKind::Admit,
        subject: if n == 1 { member() } else { numbered(n) },
    };
    let mut ledger = Ledger::empty();
    ledger.admitted.insert(member());
    let all: Vec<Decision> = (1..=2881).map(decision).collect();
    ledger.standing.decisions.insert(other_admin(), all);
    let v = verdicts(&world, ledger);
    // when
    freeze_first(&world.access, &v, other_admin(), 0)
        .await
        .unwrap();
    // then
    let entries = world.shared.scan(FREEZE_PREFIX).await.unwrap();
    let parts = entries.iter().filter_map(|e| decode_part(e).unwrap());
    let items = collect(parts.collect()).remove(0).items;
    assert_eq!(items.len(), 2880);
    assert_eq!(items[0], decision(1));
}

#[test]
fn in_effect_follows_the_list() {
    use AclKind::{Admit, Block, Boot, Close, Exclude, Grant, Revoke};
    let (p, yes, no) = (pid(4), pid(5), pid(6));
    let mut ledger = Ledger::empty();
    ledger.admitted.insert(yes);
    ledger.admins.insert(yes);
    ledger.excluded.insert(no, Exclusion::removed(p, 10));
    ledger.standing.lost.insert(no, (p, 10));
    let check = |author, kind, subject, ts_micros| {
        let d = Decision {
            ts_micros,
            kind,
            subject,
        };
        in_effect(&ledger, author, &d)
    };
    assert!(check(p, Admit, yes, 1) && !check(p, Admit, no, 1));
    assert!(check(p, Grant, yes, 1) && !check(p, Grant, no, 1));
    for kind in [Exclude, Revoke] {
        assert!(check(p, kind, no, 10), "{kind:?}");
        assert!(!check(p, kind, yes, 10), "{kind:?}");
        assert!(!check(yes, kind, no, 10), "{kind:?}: another author");
        assert!(!check(p, kind, no, 11), "{kind:?}: another time");
    }
    assert!(check(p, Close, p, 1));
    assert!(!check(p, Block, yes, 1) && !check(p, Boot, yes, 1));
}
