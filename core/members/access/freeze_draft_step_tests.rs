//! The steps of `freeze_draft.rs` one after another, against a ledger that can be older than the
//! read of the draft.

use std::sync::Arc;

use bytes::Bytes;

use super::support::*;
use crate::clock::unix_micros;
use crate::members::access::freeze::{Decision, Freeze};
use crate::members::access::freeze_draft::Draft;
use crate::members::access::freeze_plan::Step;
use crate::members::access::freeze_write::{write_freeze, OwnRecords};
use crate::members::access::record::{revoke_key, AclKind, ACL_PREFIX};
use crate::members::access::record_input::tally_input;
use crate::members::access::tally::Ledger;
use crate::transport::net::contract::pid;
use crate::transport::net::{PeerId, Replica, ReplicaEntry};

const SECOND: u64 = 1_000_000;

/// `a` removed `x` at second 10; `b` took the role of `a` at 20 and of `d` at 30.
fn scene() -> (World, [PeerId; 3]) {
    let world = setup(Seat::Root);
    let (a, b, d) = (other_admin(), pid(5), pid(7));
    for n in [a, b, d] {
        world.given_administrator(n);
    }
    world.given_admit(1, world.root, outsider());
    world.given_exclude(10, a, outsider());
    world.given_record(20, b, AclKind::Revoke, a);
    world.given_record(30, b, AclKind::Revoke, d);
    (world, [a, b, d])
}

async fn ledger_of(world: &World) -> Arc<Ledger> {
    world.refresh().await;
    world.ledger()
}

async fn draft_of(world: &World) -> Draft {
    let entries = world.shared.scan(ACL_PREFIX).await.unwrap();
    let (input, _) = tally_input(world.root, world.me, &entries);
    Draft::new(input, &entries, unix_micros())
}

fn freeze(world: &World, subject: PeerId, by: PeerId, at: u64) -> Freeze {
    Freeze {
        author: world.me,
        subject,
        by,
        at_micros: at * SECOND,
        items: Vec::<Decision>::new(),
    }
}

/// The own revocation of `d`, which keeps the list on its own.
fn second_step(world: &World, d: PeerId) -> Step {
    Step::FreezeAndRevoke(freeze(world, d, world.me, 30))
}

fn names(step: Option<Step>) -> Option<PeerId> {
    match step {
        Some(Step::Freeze(f)) => Some(f.by),
        _ => None,
    }
}

#[tokio::test]
async fn the_second_step_is_checked_after_the_first() {
    let (world, [a, b, d]) = scene();
    let l = ledger_of(&world).await;
    let own = OwnRecords::default();
    let mut draft = draft_of(&world).await;
    let alone = draft.check(&l, &own, second_step(&world, d));
    assert_eq!(alone, Some(second_step(&world, d)));
    // a freeze without decisions brings `x` back
    let mut draft = draft_of(&world).await;
    let first = Step::Freeze(freeze(&world, a, b, 20));
    draft.check(&l, &own, first).expect("unchecked");
    assert_eq!(
        names(draft.check(&l, &own, second_step(&world, d))),
        Some(b)
    );
}

#[tokio::test]
async fn a_withdrawn_freeze_leaves_the_draft() {
    let (world, [a, b, d]) = scene();
    let held = freeze(&world, a, b, 20);
    let l = ledger_of(&world).await;
    write_freeze(&*world.shared, &held, &l).await.unwrap();
    let l = ledger_of(&world).await;
    assert!(l.is_member(&outsider()));
    let own = OwnRecords::default();
    let mut draft = draft_of(&world).await;
    draft.check(&l, &own, Step::Withdraw(a)).expect("unchecked");
    assert_eq!(
        names(draft.check(&l, &own, second_step(&world, d))),
        Some(b)
    );
}

/// The step for `a` against the ledger before the role came back at second 22.
async fn after_a_later_grant(own_key: impl Fn(&World, PeerId)) -> (World, PeerId, Option<Step>) {
    let (world, [a, b, d]) = scene();
    let stale = ledger_of(&world).await;
    world.given_grant(22, d, a);
    own_key(&world, a);
    let step = Step::FreezeAndRevoke(freeze(&world, a, world.me, 20));
    let mut draft = draft_of(&world).await;
    let answer = draft.check(&stale, &OwnRecords::default(), step);
    (world, b, answer)
}

#[tokio::test]
async fn a_live_later_revocation_stays_in_the_draft() {
    let (world, _, answer) = after_a_later_grant(|w, a| {
        w.given_record(25, w.me, AclKind::Revoke, a);
    })
    .await;
    let step = Step::FreezeAndRevoke(freeze(&world, other_admin(), world.me, 20));
    assert_eq!(answer, Some(step));
}

#[tokio::test]
async fn a_withdrawn_revocation_moves_after_its_takeback() {
    let (_, b, answer) = after_a_later_grant(|w, a| {
        w.shared.put_raw(ReplicaEntry {
            author: w.me,
            key: revoke_key(&a),
            value: Bytes::new(),
            ts_micros: 30 * SECOND,
        });
    })
    .await;
    assert_eq!(names(answer), Some(b));
}
