//! A random network for the model tests of the freezes: nodes with their own clocks, the live
//! records, the freezes, and the actions of the members.
//!
//! What it does: builds histories by the rules of the member actions and of the creator node.
//! What it doesn't do: no counting of its own; every ledger comes from `tally`. No replica, no I/O.

use std::collections::{BTreeMap, BTreeSet};

use crate::members::access::authority::{Power, PowerIn};
use crate::members::access::freeze::Freeze;
use crate::members::access::record::{AclKind, Via};
use crate::members::access::tally::{tally, Ledger, TallyInput, VoteIn};
use crate::transport::net::PeerId;

use super::Dice;

/// (author, kind, subject). An exclusion of the author itself is a departure.
pub(super) type Key = (PeerId, AclKind, PeerId);

/// The network seen by its creator, the first node.
#[derive(Clone)]
pub(super) struct Net {
    pub(super) nodes: Vec<PeerId>,
    pub(super) live: BTreeMap<Key, u64>,
    /// (author, subject) → freeze.
    pub(super) freezes: BTreeMap<(PeerId, PeerId), Freeze>,
    /// The last time of each own key, withdrawn records included.
    top: BTreeMap<Key, u64>,
    pub(super) now: u64,
    skew: BTreeMap<PeerId, i64>,
    /// The ledger of the current records.
    pub(super) counted: Option<Ledger>,
}

impl Net {
    pub(super) fn new(nodes: &[PeerId], dice: &mut Dice) -> Net {
        Net {
            nodes: nodes.to_vec(),
            live: BTreeMap::new(),
            freezes: BTreeMap::new(),
            top: BTreeMap::new(),
            now: 1000,
            skew: nodes.iter().map(|n| (*n, dice.skew())).collect(),
            counted: None,
        }
    }

    fn root(&self) -> PeerId {
        self.nodes[0]
    }

    fn input(&self, with_freezes: bool) -> TallyInput {
        let freezes = self.freezes.values().filter(|_| with_freezes);
        TallyInput {
            me: self.root(),
            root: self.root(),
            votes: self.live.iter().filter_map(vote_of).collect(),
            powers: self.live.iter().filter_map(power_in).collect(),
            notes: BTreeMap::new(),
            freezes: freezes.cloned().collect(),
        }
    }

    /// The ledger with the freezes.
    pub(super) fn ledger(&mut self) -> Ledger {
        if self.counted.is_none() {
            self.counted = Some(tally(&self.input(true)));
        }
        self.counted.clone().expect("counted above")
    }

    /// The ledger of the same records without any freeze.
    pub(super) fn plain_ledger(&self) -> Ledger {
        tally(&self.input(false))
    }

    /// Members and admins, without the nodes of `but`.
    pub(super) fn roles(&self, l: &Ledger, but: &[PeerId]) -> (BTreeSet<PeerId>, BTreeSet<PeerId>) {
        let nodes = self.nodes.iter().copied();
        let kept: Vec<PeerId> = nodes.filter(|n| !but.contains(n)).collect();
        let members = kept.iter().copied().filter(|n| l.is_member(n));
        let admins = kept.iter().copied().filter(|n| l.is_admin(n));
        (members.collect(), admins.collect())
    }

    /// The time of a new record: the own clock, after the own earlier time of the key, and not
    /// before `at_least`.
    fn stamp(&mut self, key: Key, at_least: u64, dice: &mut Dice) -> u64 {
        self.now += dice.upto(5);
        let clock = (self.now as i64 + self.skew[&key.0]).max(1) as u64;
        let own = self.top.get(&key).map_or(0, |t| t + 1);
        clock.max(own).max(at_least)
    }

    fn write(&mut self, key: Key, ts: u64) {
        self.top.insert(key, ts);
        self.live.insert(key, ts);
        self.counted = None;
    }

    fn put(&mut self, seen: &Ledger, key: Key, dice: &mut Dice) {
        let ts = self.stamp(key, seen.standing.floor(key.0, key.1, key.2), dice);
        self.write(key, ts);
    }

    fn withdraw(&mut self, key: Key, dice: &mut Dice) -> bool {
        let ts = self.stamp(key, 0, dice);
        self.top.insert(key, ts);
        let had = self.live.remove(&key).is_some();
        if had {
            self.counted = None;
        }
        had
    }

    pub(super) fn freeze(&mut self, freeze: Freeze) {
        self.freezes.insert((freeze.author, freeze.subject), freeze);
        self.counted = None;
    }

    /// One action of an admin, or the departure of a former admin.
    pub(super) fn step(&mut self, dice: &mut Dice) {
        if dice.chance(5) {
            let node = dice.pick(&self.nodes);
            self.skew.insert(node, dice.skew());
        }
        let seen = self.ledger();
        let stays = |n: &&PeerId| seen.is_member(n) && !seen.is_admin(n);
        let former: Vec<PeerId> = seen.standing.lost.keys().filter(stays).copied().collect();
        if !former.is_empty() && dice.chance(10) {
            let a = dice.pick(&former);
            return self.put(&seen, (a, AclKind::Exclude, a), dice);
        }
        let admins: Vec<PeerId> = seen.admins.iter().copied().collect();
        let me = dice.pick(&admins);
        let others: Vec<PeerId> = self.nodes.iter().copied().filter(|n| *n != me).collect();
        let subject = dice.pick(&others);
        self.act(&seen, me, subject, dice);
    }

    fn act(&mut self, seen: &Ledger, me: PeerId, s: PeerId, dice: &mut Dice) {
        use AclKind::{Admit, Exclude, Revoke};
        let removable = s != self.root();
        match dice.below(11) {
            0..=2 if !seen.is_member(&s) && !self.live.contains_key(&(s, Exclude, s)) => {
                self.put(seen, (me, Admit, s), dice)
            }
            3..=5 if seen.is_member(&s) && !seen.is_admin(&s) => self.grant(seen, me, s, dice),
            6 if seen.is_admin(&s) && removable => self.remove(seen, (me, Revoke, s), dice),
            7 if seen.is_member(&s) && removable => self.remove(seen, (me, Exclude, s), dice),
            8 => {
                self.withdraw((me, Exclude, s), dice);
            }
            9 => self.give_up(seen, (me, Exclude, me), dice),
            10 => self.give_up(seen, (me, Revoke, me), dice),
            _ => {}
        }
    }

    /// The own revocation is withdrawn first; that alone can give the role back.
    fn grant(&mut self, seen: &Ledger, me: PeerId, s: PeerId, dice: &mut Dice) {
        if self.withdraw((me, AclKind::Revoke, s), dice) && self.ledger().is_admin(&s) {
            return;
        }
        self.put(seen, (me, AclKind::Grant, s), dice);
    }

    /// An admin leaves or gives up its role.
    fn give_up(&mut self, seen: &Ledger, key: Key, dice: &mut Dice) {
        if dice.chance(30) && seen.admins.len() > 1 && key.0 != self.root() {
            self.put(seen, key, dice);
        }
    }

    /// A revocation or an exclusion: the freezes first, then the record. Sometimes the node stops
    /// between the two.
    fn remove(&mut self, seen: &Ledger, key: Key, dice: &mut Dice) {
        let (me, kind, s) = key;
        let at = self.stamp(key, seen.standing.floor(me, kind, s), dice);
        self.freeze_removed(seen, me, s, at);
        if dice.chance(3) {
            return;
        }
        let ts = self.stamp(key, at, dice);
        self.write(key, ts);
    }

    fn freeze_removed(&mut self, seen: &Ledger, me: PeerId, s: PeerId, at: u64) {
        let st = &seen.standing;
        let had_role = seen.is_admin(&s) || st.lost.contains_key(&s) || st.frozen.contains_key(&s);
        let has_data = st.decisions.contains_key(&s) || self.freezes.contains_key(&(me, s));
        if !had_role && !has_data {
            return;
        }
        // The freezes that the removed admin holds get the signature of the remover.
        for f in st
            .frozen
            .values()
            .filter(|f| f.author == s && f.subject != me)
        {
            self.freeze(Freeze {
                author: me,
                ..f.clone()
            });
        }
        if s != me {
            self.freeze_of(seen, me, s, (me, at));
        }
    }

    /// The freeze of `author` about `s` from the counted decisions.
    fn freeze_of(&mut self, seen: &Ledger, author: PeerId, s: PeerId, removal: (PeerId, u64)) {
        let items = seen.standing.decisions.get(&s).cloned();
        self.freeze(Freeze {
            author,
            subject: s,
            by: removal.0,
            at_micros: removal.1,
            items: items.unwrap_or_default(),
        });
    }

    /// The creator node signs the freezes of other admins again; with `missing` it also writes the
    /// freezes that nobody wrote.
    pub(super) fn confirm(&mut self, missing: bool) {
        let (seen, root) = (self.ledger(), self.root());
        if !seen.is_admin(&root) {
            return;
        }
        for f in seen.standing.frozen.values().filter(|f| f.author != root) {
            self.freeze(Freeze {
                author: root,
                ..f.clone()
            });
        }
        let open = |s: &PeerId| {
            missing && !seen.is_admin(s) && !seen.standing.frozen.contains_key(s) && *s != root
        };
        for (s, removal) in seen.standing.lost.iter().filter(|(s, _)| open(s)) {
            self.freeze_of(&seen, root, *s, *removal);
        }
    }

    /// The creator node freezes and revokes the former admins that the ledger does not show as such.
    pub(super) fn confirm_hidden(&mut self, dice: &mut Dice) {
        let (seen, root) = (self.ledger(), self.root());
        if !seen.is_admin(&root) {
            return;
        }
        let st = &seen.standing;
        for s in &st.hidden {
            let records = [st.latest.get(s), st.decided.get(s)];
            let decided = st.decisions.get(s).into_iter().flatten();
            let times = records.into_iter().flatten().copied();
            let after = times.chain(decided.map(|d| d.ts_micros)).max();
            let key = (root, AclKind::Revoke, *s);
            let floor = st.floor(root, AclKind::Revoke, *s);
            let at = self.stamp(key, floor.max(after.map_or(0, |t| t + 1)), dice);
            self.freeze_of(&seen, root, *s, (root, at));
            let ts = self.stamp(key, at, dice);
            self.write(key, ts);
        }
    }
}

fn vote_of((&(voter, kind, subject), &ts_micros): (&Key, &u64)) -> Option<VoteIn> {
    (kind == AclKind::Exclude).then_some(VoteIn {
        voter,
        subject,
        ts_micros,
    })
}

fn power_in((&(author, kind, subject), &ts_micros): (&Key, &u64)) -> Option<PowerIn> {
    let power = match kind {
        AclKind::Admit => Power::Admit(Via::Invite),
        AclKind::Grant => Power::Grant,
        AclKind::Revoke => Power::Revoke,
        AclKind::Close => Power::Close,
        _ => return None,
    };
    Some(PowerIn {
        author,
        power,
        subject,
        ts_micros,
    })
}
