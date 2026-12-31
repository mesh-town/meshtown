//! Random histories of one network with a fixed seed: the creator acts through `apply`, the other
//! admins write their records, leave or give the role up. A pass of the creator runs now and then,
//! with the waits moved forward. The freezes must not change the list of an honest history, and later
//! rewrites of a former admin must not change it either.

use std::time::{Duration, Instant};

use rand::{Rng, SeedableRng};
use rand_pcg::Pcg64Mcg;

use super::confirm_tests::pass;
use super::freeze_scene_tests::{roster, take_back, Roster};
use super::support::*;
use crate::clock::unix_micros;
use crate::members::access::actions::{ActionRefusal, MemberAction};
use crate::members::access::freeze_confirm::{Waits, SETTLE};
use crate::members::access::record::{exclude_key, key_for, AclKind};
use crate::members::access::record_input::tally_input;
use crate::members::access::tally::{tally, Ledger};
use crate::transport::net::contract::pid;
use crate::transport::net::PeerId;

const KINDS: [AclKind; 4] = [
    AclKind::Admit,
    AclKind::Grant,
    AclKind::Revoke,
    AclKind::Exclude,
];

struct Dice(Pcg64Mcg);

impl Dice {
    fn below(&mut self, n: u64) -> u64 {
        self.0.next_u64() % n
    }

    fn pick<T: Copy>(&mut self, from: &[T]) -> T {
        from[self.below(from.len() as u64) as usize]
    }
}

#[tokio::test]
async fn random_histories_keep_the_list() {
    let mut dice = Dice(Pcg64Mcg::seed_from_u64(5));
    // Cases in which the records alone, without freezes, would change the list.
    let mut decisive = 0;
    for history in 0..200 {
        let start = unix_micros();
        let world = setup(Seat::Root);
        for n in [2, 4, 5] {
            world.given_admit(1, world.root, pid(n));
        }
        world.refresh().await;
        let mut time = Passes::new();
        for step in 0..15 {
            one_step(&world, &mut dice).await;
            if dice.below(3) == 0 {
                time.run(&world).await;
            }
            let (with, plain) = both(&world).await;
            assert_eq!(
                roster(&with),
                roster(&plain),
                "history {history}, step {step}"
            );
        }
        time.run(&world).await;
        decisive += u32::from(rewrites_change_nothing(history, &world, start, &mut dice).await);
    }
    // The count depends on the clock, so the limit is far below the usual 30 to 40.
    assert!(decisive >= 5, "too few cases: {decisive}");
}

/// The waits of the passes and a clock that moves past the wait at each run.
struct Passes {
    waits: Waits,
    now: Instant,
}

impl Passes {
    fn new() -> Passes {
        Passes {
            waits: Waits::default(),
            now: Instant::now(),
        }
    }

    async fn run(&mut self, world: &World) {
        pass(world, &mut self.waits, self.now).await.unwrap();
        self.waits.note_sync();
        self.now += SETTLE;
        pass(world, &mut self.waits, self.now).await.unwrap();
        self.now += Duration::from_secs(1);
    }
}

/// The tally of the replica with its freezes and without them.
async fn both(world: &World) -> (Ledger, Ledger) {
    let entries = world.shared_entries().await;
    let (mut input, _) = tally_input(world.root, world.me, &entries);
    let with = tally(&input);
    input.freezes.clear();
    (with, tally(&input))
}

fn others(world: &World) -> Vec<PeerId> {
    let all = (2..=5).map(pid);
    all.filter(|p| *p != world.me).collect()
}

async fn one_step(world: &World, dice: &mut Dice) {
    let ledger = world.ledger();
    let admins: Vec<PeerId> = ledger.admins.iter().copied().collect();
    let author = dice.pick(&admins);
    let subject = dice.pick(&others(world));
    if author == world.me || dice.below(3) == 0 {
        return creator_acts(world, subject, dice).await;
    }
    admin_writes(world, author, subject, dice);
    world.refresh().await;
}

async fn creator_acts(world: &World, p: PeerId, dice: &mut Dice) {
    use MemberAction::*;
    let acts = [
        Admit(p),
        Grant(p),
        Grant(p),
        Revoke(p),
        Exclude(p, None),
        Unexclude(p),
    ];
    let act = acts[dice.below(acts.len() as u64) as usize].clone();
    let result = world.apply(act).await;
    assert!(
        !matches!(result, Err(ActionRefusal::Write(_))),
        "{result:?}"
    );
}

/// One record of another admin, by the rules of the member actions.
fn admin_writes(world: &World, me: PeerId, s: PeerId, dice: &mut Dice) {
    use AclKind::{Admit, Exclude, Grant, Revoke};
    let l = world.ledger();
    let write = |kind, subject| given_micros(world, unix_micros(), me, kind, subject);
    let removable = s != world.root && s != me;
    match dice.below(10) {
        0 | 1 if !l.is_member(&s) && !l.excluded.contains_key(&s) => write(Admit, s),
        2 | 3 if l.is_member(&s) && !l.is_admin(&s) => write(Grant, s),
        4 if l.is_admin(&s) && removable => write(Revoke, s),
        5 if l.is_member(&s) && removable => write(Exclude, s),
        6 if s != me => take_back(world, me, exclude_key(&s)),
        7 if dice.below(5) == 0 => write(Exclude, me),
        8 | 9 if me != world.root && dice.below(3) == 0 => write(Revoke, me),
        _ => {}
    }
}

/// Every frozen node takes records back and dates new ones back. Returns whether the records alone
/// would change the list.
async fn rewrites_change_nothing(history: u32, world: &World, start: u64, dice: &mut Dice) -> bool {
    let (before, plain_before) = both(world).await;
    for who in before.standing.frozen.keys() {
        rewrite_by(world, *who, start, dice);
    }
    let (after, plain_after) = both(world).await;
    let (old, new): (Roster, Roster) = (roster(&before), roster(&after));
    assert_eq!(new, old, "history {history}: rewrites changed the list");
    roster(&plain_after) != roster(&plain_before)
}

fn rewrite_by(world: &World, who: PeerId, start: u64, dice: &mut Dice) {
    let nodes = others(world);
    for s in nodes.iter().copied().filter(|s| *s != who) {
        for kind in KINDS {
            if dice.below(3) == 0 {
                take_back(world, who, key_for(kind, &s));
            }
        }
    }
    for _ in 0..12 {
        let at = start + dice.below(unix_micros() - start + 1);
        let s = dice.pick(&nodes);
        if s != who {
            given_micros(world, at, who, dice.pick(&KINDS), s);
        }
    }
}
