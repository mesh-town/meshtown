//! Model tests of the freezes on random histories of a network with a fixed seed.
//!
//! What it does: compares the tally with freezes to the tally without them on histories of member
//! actions, and checks that other records and freezes of former admins do not change the roles.
//! What it doesn't do: no fixed scenes; those are in `frozen_tests.rs`.

#[path = "frozen_model_support.rs"]
mod model;

use std::collections::BTreeSet;

use rand::{Rng, SeedableRng};
use rand_pcg::Pcg64Mcg;

use crate::members::access::freeze::{Decision, Freeze};
use crate::members::access::record::AclKind;
use crate::transport::net::contract::pid;
use crate::transport::net::PeerId;

use model::Net;

#[test]
fn honest_histories_match_the_plain_tally() {
    let nodes = nodes();
    let mut dice = Dice::new(1);
    for history in 0..2000 {
        let (mut net, creator_is_online, steps) = setup(&nodes, &mut dice);
        for _ in 0..steps {
            net.step(&mut dice);
            let (new, plain) = (net.ledger(), net.plain_ledger());
            assert_eq!(
                net.roles(&new, &[]),
                net.roles(&plain, &[]),
                "history {history}: (members, admins) with and without freezes\n{}",
                net.dump()
            );
            when_the_creator_takes_a_turn(&mut net, creator_is_online, &mut dice);
        }
    }
}

#[test]
fn forgeries_do_not_change_the_ledger() {
    let nodes = nodes();
    let mut dice = Dice::new(2);
    // Cases in which the records alone, without freezes, would change the roles.
    let mut decisive = 0;
    for history in 0..600 {
        let (mut net, creator_is_online, steps) = setup(&nodes, &mut dice);
        for _ in 0..steps {
            net.step(&mut dice);
            when_the_creator_takes_a_turn(&mut net, creator_is_online, &mut dice);
        }
        net.confirm(true);
        net.confirm_hidden(&mut dice);
        only_the_creator_freezes(history, &mut net, &mut dice);
        decisive += then_former_admins_cannot_change_the_roles(history, &mut net, &mut dice);
    }
    assert!(
        decisive >= 50,
        "too few cases that change the plain tally: {decisive}"
    );
}

/// Any former admins write other records and freezes: the ledger is the one of the creator freezes.
fn only_the_creator_freezes(history: u32, net: &mut Net, dice: &mut Dice) {
    let seen = net.ledger();
    let st = &seen.standing;
    let former = st.lost.keys().chain(&st.hidden).copied();
    let former: Vec<PeerId> = former.filter(|p| *p != pid(1)).collect();
    if former.is_empty() {
        return;
    }
    let who = dice.some_of(&former);
    let mut other = net.rewrite_by(&who, dice);
    assert!(
        other.ledger() == other.creator_ledger(),
        "history {history}: a freeze of {who:?} counts\n{}",
        other.dump()
    );
}

/// Three tries for the former admins that the creator froze. Returns how many of them change the
/// roles of the plain tally.
fn then_former_admins_cannot_change_the_roles(history: u32, net: &mut Net, dice: &mut Dice) -> u32 {
    let before = net.ledger();
    let root = pid(1);
    let frozen = before.standing.frozen.values();
    let by_creator = frozen.filter(|f| f.author == root && !before.is_admin(&f.subject));
    let former: Vec<PeerId> = by_creator.map(|f| f.subject).collect();
    if former.is_empty() {
        return 0;
    }
    let plain_before = net.plain_ledger();
    let mut decisive = 0;
    for _ in 0..3 {
        let who = dice.some_of(&former);
        let mut other = net.rewrite_by(&who, dice);
        let after = other.ledger();
        let gained = |p: &PeerId| after.is_admin(p) || (after.is_member(p) && !before.is_member(p));
        assert!(
            other.roles(&after, &who) == net.roles(&before, &who) && !who.iter().any(gained),
            "history {history}: former admins {who:?} changed the roles\nbefore: {}\nafter: {}",
            net.dump(),
            other.dump()
        );
        let plain = other.plain_ledger();
        decisive += u32::from(other.roles(&plain, &who) != net.roles(&plain_before, &who));
    }
    decisive
}

fn when_the_creator_takes_a_turn(net: &mut Net, online: bool, dice: &mut Dice) {
    if online && dice.chance(70) {
        net.confirm(dice.chance(50));
        net.confirm_hidden(dice);
    }
}

/// The ids of the largest network; `pid(1)` is the creator.
fn nodes() -> Vec<PeerId> {
    (1..=6).map(pid).collect()
}

/// A network of 3 to 6 nodes, whether its creator node is online, and a history of 5 to 30 steps.
fn setup(nodes: &[PeerId], dice: &mut Dice) -> (Net, bool, u64) {
    let size = 3 + dice.below(4) as usize;
    let net = Net::new(&nodes[..size], dice);
    (net, dice.chance(60), 5 + dice.below(26))
}

/// A repeatable source of choices.
pub(super) struct Dice(Pcg64Mcg);

impl Dice {
    pub(super) fn new(seed: u64) -> Dice {
        Dice(Pcg64Mcg::seed_from_u64(seed))
    }

    /// A number from 0 to `n - 1`.
    pub(super) fn below(&mut self, n: u64) -> u64 {
        self.0.next_u64() % n
    }

    /// A number from 1 to `n`.
    fn upto(&mut self, n: u64) -> u64 {
        1 + self.below(n)
    }

    pub(super) fn chance(&mut self, percent: u64) -> bool {
        self.below(100) < percent
    }

    fn pick<T: Copy>(&mut self, from: &[T]) -> T {
        from[self.below(from.len() as u64) as usize]
    }

    /// From one to all of the items.
    pub(super) fn some_of<T: Copy>(&mut self, from: &[T]) -> Vec<T> {
        let mut rest = from.to_vec();
        let count = self.upto(rest.len() as u64);
        let take = |_| rest.swap_remove(self.below(rest.len() as u64) as usize);
        (0..count).map(take).collect()
    }

    /// A clock error: none, small, or far behind.
    fn skew(&mut self) -> i64 {
        match self.below(5) {
            0..=2 => 0,
            3 => self.below(121) as i64 - 60,
            _ => -100 - self.below(801) as i64,
        }
    }
}

impl Net {
    /// The records and freezes, for a failure message.
    pub(super) fn dump(&self) -> String {
        let number = |p: &PeerId| 1 + self.nodes.iter().position(|n| n == p).unwrap_or(99);
        let mut out = String::from("nodes:");
        for (i, n) in self.nodes.iter().enumerate() {
            out += &format!("\n  {} = {}", i + 1, n.fmt_short());
        }
        for ((a, kind, s), ts) in &self.live {
            out += &format!("\n{ts:6} {} {kind:?} {}", number(a), number(s));
        }
        for ((a, s), f) in &self.freezes {
            let (by, at) = (number(&f.by), f.at_micros);
            out += &format!("\nfreeze {} -> {} by {by} at {at}:", number(a), number(s));
            for d in &f.items {
                out += &format!(" ({} {:?} {})", d.ts_micros, d.kind, number(&d.subject));
            }
        }
        out
    }

    /// The former admins `who` delete some of their records and write other records and freezes.
    /// A departure can only get later, as in a merge of replicas.
    pub(super) fn rewrite_by(&self, who: &[PeerId], dice: &mut Dice) -> Net {
        let mut net = self.clone();
        let top = self.now + 100;
        for a in who {
            net.live.retain(|(x, kind, s), _| {
                let departure = *kind == AclKind::Exclude && x == s;
                x != a || departure || !dice.chance(50)
            });
            for _ in 0..dice.upto(8) {
                net.other_record(*a, top, dice);
            }
            for _ in 0..dice.below(4) {
                net.other_freeze(*a, top, dice);
            }
        }
        net.counted = None;
        net
    }

    fn other_record(&mut self, a: PeerId, top: u64, dice: &mut Dice) {
        use AclKind::{Admit, Close, Exclude, Grant, Revoke};
        // `None` is a departure.
        let kinds = [Some(Admit), Some(Grant), Some(Grant), Some(Revoke)];
        let kinds = [&kinds[..], &[Some(Exclude), None, Some(Close)]].concat();
        let (kind, s) = match dice.pick(&kinds) {
            None => (Exclude, a),
            Some(Close) => (Close, a),
            Some(kind) => (kind, dice.pick(&self.nodes)),
        };
        let departure = kind == Exclude && s == a;
        let old = self.live.get(&(a, kind, s)).filter(|_| departure);
        let ts = dice.upto(top).max(old.copied().unwrap_or(0));
        self.live.insert((a, kind, s), ts);
    }

    fn other_freeze(&mut self, a: PeerId, top: u64, dice: &mut Dice) {
        let others: Vec<PeerId> = self.nodes.iter().copied().filter(|n| *n != a).collect();
        let s = dice.pick(&others);
        let count = dice.below(4);
        let item = |_| Decision {
            ts_micros: dice.upto(top),
            kind: dice.pick(&[AclKind::Admit, AclKind::Exclude, AclKind::Grant]),
            subject: dice.pick(&self.nodes),
        };
        let items: BTreeSet<Decision> = (0..count).map(item).collect();
        let any = dice.pick(&self.nodes);
        let by = dice.pick(&[a, a, any]);
        self.freeze(Freeze {
            author: a,
            subject: s,
            by,
            at_micros: dice.upto(top),
            items: items.into_iter().collect(),
        });
        if dice.chance(70) {
            self.live.insert((a, AclKind::Revoke, s), dice.upto(top));
        }
    }
}
