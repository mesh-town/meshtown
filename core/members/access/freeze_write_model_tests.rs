//! Random histories of one network with a fixed seed: the creator acts through `apply`, the other
//! admins write their records, leave or give the role up. A pass of the creator runs now and then,
//! with the waits moved forward. The freezes must not change the list of an honest history, and later
//! rewrites of a former admin must not change it either, also when the creator then removes it and
//! takes the removal back.

use std::time::{Duration, Instant};

use rand::{Rng, SeedableRng};
use rand_pcg::Pcg64Mcg;

use super::confirm_tests::pass;
use super::freeze_scene_tests::{roster, take_back, Roster};
use super::support::*;
use crate::clock::unix_micros;
use crate::members::access::actions::{ActionRefusal, MemberAction};
use crate::members::access::freeze_confirm::{Waits, SETTLE};
use crate::members::access::record::{exclude_key, key_for, revoke_key, AclKind};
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
    let mut returns = 0;
    // Cases in which a new admission or grant without the copies would bring a node or a role back.
    let mut kept = 0;
    let mut counts = Counts::default();
    for history in 0..200 {
        let start = unix_micros();
        let world = setup(Seat::Root);
        for n in [2, 4, 5] {
            world.given_admit(1, world.root, pid(n));
        }
        world.refresh().await;
        let mut time = Passes::new();
        for step in 0..15 {
            kept += u32::from(one_step(history, &world, &mut dice, &mut counts).await);
            if dice.below(3) == 0 {
                time.run(&world).await;
            }
            if step % 5 == 4 {
                returns += returns_change_nothing(history, &world, start, &mut dice).await;
            }
            let (with, plain) = both(&world).await;
            assert_eq!(
                roster(&with),
                roster(&plain),
                "history {history}, step {step}"
            );
        }
        kept += returns_keep_the_list(history, &world, &mut counts).await;
        time.run(&world).await;
        decisive += u32::from(rewrites_change_nothing(history, &world, start, &mut dice).await);
    }
    // The count depends on the clock, so the limit is far below the usual 30 to 40.
    assert!(decisive >= 5, "too few cases: {decisive}");
    assert!(returns >= 20, "too few removals: {returns}");
    assert!(kept >= 5, "too few cases for the copies: {kept}");
    eprintln!("{counts:?}");
    let saved = counts.saved;
    // The count depends on the clock and is small here; `keep_list_model_tests` has the volume.
    assert!(saved >= 1, "no case for the kept list: {saved}");
}

/// What the admissions and grants of the creator did.
#[derive(Default, Debug)]
struct Counts {
    /// Done, where the new record alone takes a node or a role.
    saved: u32,
    refused: u32,
    /// A takeback of the own revocation: the list changes before the copies.
    takebacks: u32,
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
        self.waits.note_sync(pid(200));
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

async fn one_step(history: u32, world: &World, dice: &mut Dice, counts: &mut Counts) -> bool {
    let ledger = world.ledger();
    let admins: Vec<PeerId> = ledger.admins.iter().copied().collect();
    let author = dice.pick(&admins);
    let subject = dice.pick(&others(world));
    if author == world.me || dice.below(3) == 0 {
        return creator_acts(history, world, subject, dice, counts).await;
    }
    admin_writes(world, author, subject, dice);
    world.refresh().await;
    false
}

/// Whether some node other than `p` is back in the list `after` or got a role there.
fn brought_back(before: &Ledger, after: &Ledger, p: PeerId) -> bool {
    let members = after.admitted.iter().filter(|s| after.is_member(s));
    let new_members = members.filter(|s| !before.is_member(s));
    let new_admins = after.admins.difference(&before.admins);
    new_members.chain(new_admins).any(|s| *s != p)
}

/// The nodes other than `p` that are out of the list `after` or lost their role there.
fn took(before: &Ledger, after: &Ledger, p: PeerId) -> Vec<PeerId> {
    let members = before.admitted.iter().filter(|s| before.is_member(s));
    let out = members.filter(|s| !after.is_member(s));
    let demoted = before.admins.difference(&after.admins);
    out.chain(demoted).copied().filter(|s| *s != p).collect()
}

/// The list when the creator writes the record of the action and no copies.
async fn without_copies(world: &World, act: &MemberAction) -> Option<Ledger> {
    let (kind, p) = match act {
        MemberAction::Admit(p) => (AclKind::Admit, *p),
        MemberAction::Grant(p) => (AclKind::Grant, *p),
        _ => return None,
    };
    let copy = copy_of(world).await;
    given_micros(&copy, unix_micros(), copy.me, kind, p);
    Some(both(&copy).await.0)
}

/// Every other admin is removed and let in again in a copy of the network. Returns the number of
/// cases that the copies of the removals decided.
async fn returns_keep_the_list(history: u32, world: &World, counts: &mut Counts) -> u32 {
    let mut kept = 0;
    let admins = world.ledger().admins.clone();
    for p in admins.into_iter().filter(|p| *p != world.me) {
        let copy = copy_of(world).await;
        for act in [MemberAction::Exclude(p, None), MemberAction::Admit(p)] {
            kept += u32::from(checked(history, &copy, act, counts).await);
        }
    }
    kept
}

/// Returns whether the copies of the removals decided the result.
async fn creator_acts(
    history: u32,
    world: &World,
    p: PeerId,
    dice: &mut Dice,
    counts: &mut Counts,
) -> bool {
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
    checked(history, world, act, counts).await
}

/// Applies the action of the creator and checks the list of the other nodes.
async fn checked(history: u32, world: &World, act: MemberAction, counts: &mut Counts) -> bool {
    let (before, plain) = (world.ledger(), without_copies(world, &act).await);
    let p = match &act {
        MemberAction::Admit(p) | MemberAction::Grant(p) => *p,
        _ => world.me,
    };
    let revoked = world.live_of(world.me, &revoke_key(&p)).await.is_some();
    let result = world.apply(act.clone()).await;
    assert!(
        !matches!(result, Err(ActionRefusal::Write(_))),
        "{result:?}"
    );
    let refused = plain.is_some() && result == Err(ActionRefusal::NoEffect);
    counts.refused += u32::from(refused);
    let Some(plain) = plain.filter(|_| result == Ok(true)) else {
        return false;
    };
    let now = world.ledger();
    assert!(
        !brought_back(&before, &now, p),
        "history {history}: {act:?}"
    );
    // A takeback alone: the list is the one that the records give without my revocation.
    let gone = world.live_of(world.me, &revoke_key(&p)).await.is_none();
    let takeback = matches!(act, MemberAction::Grant(_)) && revoked && gone;
    let out = took(&before, &now, p);
    counts.takebacks += u32::from(takeback);
    assert!(
        takeback || out.is_empty(),
        "history {history}: {act:?}: {out:?}"
    );
    counts.saved += u32::from(!takeback && !took(&before, &plain, p).is_empty());
    brought_back(&before, &plain, p)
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

/// A network with the same records.
async fn copy_of(world: &World) -> World {
    let copy = setup(Seat::Root);
    for e in world.shared_entries().await {
        copy.shared.put_raw(e);
    }
    copy.refresh().await;
    copy
}

/// The creator removes `q` and takes the removal back; gives the list of the other nodes.
async fn remove_and_return(world: &World, q: PeerId) -> Roster {
    for act in [MemberAction::Exclude(q, None), MemberAction::Unexclude(q)] {
        let result = world.apply(act).await;
        assert!(
            !matches!(result, Err(ActionRefusal::Write(_))),
            "{result:?}"
        );
    }
    let mut list = roster(&world.ledger());
    for set in [&mut list.0, &mut list.1, &mut list.2] {
        set.remove(&q);
    }
    list
}

/// In the middle of a history each frozen node rewrites its records in one copy of the network and
/// not in the other. A node that the return makes an admin again writes by right, so it is not a
/// case. Returns the number of cases.
async fn returns_change_nothing(history: u32, world: &World, start: u64, dice: &mut Dice) -> u32 {
    let held: Vec<PeerId> = world.ledger().standing.frozen.keys().copied().collect();
    let mut cases = 0;
    for q in &held {
        let (honest, forged) = (copy_of(world).await, copy_of(world).await);
        rewrite_by(&forged, *q, start, dice);
        forged.refresh().await;
        let want = remove_and_return(&honest, *q).await;
        if honest.ledger().is_admin(q) {
            continue;
        }
        let got = remove_and_return(&forged, *q).await;
        assert!(!forged.ledger().is_admin(q), "history {history}: {q:?}");
        assert_eq!(got, want, "history {history}: removal of {q:?}");
        cases += 1;
    }
    cases
}
