//! Random records of four or five admins with times in whole seconds: a new grant or admission
//! leaves the other nodes as they were, or it is refused and writes nothing.

use std::collections::BTreeSet;

use rand::{Rng, SeedableRng};
use rand_pcg::Pcg64Mcg;

use super::support::*;
use crate::members::access::actions::{ActionRefusal, MemberAction};
use crate::members::access::record::AclKind;
use crate::members::access::tally::Ledger;
use crate::transport::net::contract::{pid, secret};
use crate::transport::net::PeerId;

const HISTORIES: u32 = 1_000;

struct Dice(Pcg64Mcg);

impl Dice {
    fn below(&mut self, n: u64) -> u64 {
        self.0.next_u64() % n
    }

    fn pick(&mut self, from: &[PeerId]) -> PeerId {
        from[self.below(from.len() as u64) as usize]
    }
}

/// The members and the admins without `p`.
fn others(l: &Ledger, p: PeerId) -> (BTreeSet<PeerId>, BTreeSet<PeerId>) {
    let mut members = l.admitted.clone();
    members.retain(|s| l.is_member(s) && *s != p);
    let mut admins = l.admins.clone();
    admins.remove(&p);
    (members, admins)
}

/// The creator and the admins that it made, with their random records.
fn history(world: &World, dice: &mut Dice) -> Vec<PeerId> {
    let mut admins: Vec<PeerId> = [4, 5, 6].map(pid).to_vec();
    admins.push(world.me);
    for node in &admins {
        if *node != world.root {
            world.given_administrator(*node);
        }
    }
    if world.me != world.root {
        admins.push(world.root);
    }
    let nodes: Vec<PeerId> = [3, 4, 5, 6, 7, 8, 9].map(pid).to_vec();
    for _ in 0..24 {
        record(world, &admins, &nodes, dice);
    }
    admins
}

fn record(world: &World, admins: &[PeerId], nodes: &[PeerId], dice: &mut Dice) {
    use AclKind::{Admit, Exclude, Grant, Revoke};
    let kinds = [Admit, Admit, Admit, Grant, Grant, Revoke, Exclude];
    let kind = kinds[dice.below(kinds.len() as u64) as usize];
    let (author, subject) = (dice.pick(admins), dice.pick(nodes));
    let own_takeback = author == world.me && kind == Revoke;
    if author != subject && subject != world.root && !own_takeback {
        world.given_record(3 + dice.below(30), author, kind, subject);
    }
}

/// Another admin takes the role of `p` or removes it, and `me` gives back what it had.
fn take_from(world: &World, admins: &[PeerId], dice: &mut Dice) -> (PeerId, MemberAction) {
    let other: Vec<PeerId> = admins.iter().copied().filter(|a| *a != world.me).collect();
    let by = dice.pick(&other);
    let p = dice.pick(&[pid(4), pid(5), pid(6)]);
    let exclusion = dice.below(4) == 0;
    let (kind, act) = if exclusion {
        (AclKind::Exclude, MemberAction::Admit(p))
    } else {
        (AclKind::Revoke, MemberAction::Grant(p))
    };
    if by != p {
        world.given_record(40, by, kind, p);
    }
    (p, act)
}

#[derive(Default, Debug)]
struct Counts {
    done: u32,
    refused: u32,
}

/// One history and one action of `me`.
async fn one(seat: Seat, n: u32, dice: &mut Dice, counts: &mut Counts) {
    let world = match seat {
        Seat::Root => build(secret(1).peer_id()),
        _ => build(pid(2)),
    };
    let admins = history(&world, dice);
    let (p, act) = take_from(&world, &admins, dice);
    world.refresh().await;
    let (before, entries) = (world.ledger(), world.shared_entries().await);
    match world.apply(act.clone()).await {
        Ok(true) => {
            counts.done += 1;
            let after = world.ledger();
            assert_eq!(others(&after, p), others(&before, p), "{n}: {act:?}");
        }
        Err(ActionRefusal::NoEffect) => {
            counts.refused += 1;
            assert_eq!(world.shared_entries().await, entries, "{n}: {act:?}");
        }
        Err(ActionRefusal::Write(e)) => panic!("{n}: {e}"),
        Ok(false) | Err(_) => {}
    }
}

async fn run(seat: Seat, seed: u64) -> Counts {
    let mut dice = Dice(Pcg64Mcg::seed_from_u64(seed));
    let mut counts = Counts::default();
    for n in 0..HISTORIES {
        one(seat, n, &mut dice, &mut counts).await;
    }
    eprintln!("{counts:?}");
    counts
}

#[tokio::test]
async fn an_action_of_the_creator_keeps_the_others() {
    let counts = run(Seat::Root, 7).await;
    assert!(counts.done >= HISTORIES / 3, "{counts:?}");
}

#[tokio::test]
async fn an_action_of_another_admin_keeps_the_others() {
    let counts = run(Seat::Admin, 11).await;
    assert!(counts.done >= HISTORIES / 10, "{counts:?}");
}
