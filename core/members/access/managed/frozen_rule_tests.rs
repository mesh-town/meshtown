//! Whose freezes count, and the order in which broken ones are dropped.

use std::collections::BTreeSet;

use super::support::{permutations, Scene};
use crate::members::access::record::AclKind::{self, Admit, Grant};
use crate::members::access::tally::{tally, TallyInput};
use crate::transport::net::contract::pid;
use crate::transport::net::PeerId;

/// Node `n`; node 1 is the creator.
fn p(n: u8) -> PeerId {
    pid(n)
}

/// A decision at second `at`.
fn d(at: u64, kind: AclKind, subject: u8) -> (u64, AclKind, PeerId) {
    (at, kind, p(subject))
}

/// The creator admits nodes 2 to 5 at second 1.
fn members() -> Scene {
    let mut s = Scene::new(p(1));
    for n in 2..=5 {
        s.admit(1, p(1), p(n));
    }
    s
}

fn three_is_admin(s: &Scene) -> bool {
    s.ledger().is_admin(&p(3))
}

fn frozen(s: &Scene) -> BTreeSet<PeerId> {
    s.ledger().standing.frozen.into_keys().collect()
}

/// Admins 2, 4 and 5, given the role in this order.
fn two_admins() -> Scene {
    let mut s = members();
    s.grant(2, p(1), p(2))
        .grant(3, p(1), p(4))
        .grant(4, p(1), p(5));
    s
}

/// 2 has the role and gave 3 the role.
fn granted_three() -> Scene {
    let mut s = two_admins();
    s.grant(5, p(2), p(3));
    s
}

/// The records of `s` without its freezes.
fn records_of(s: &Scene) -> Scene {
    let input = s.input();
    let mut copy = Scene::new(input.root);
    copy.load(&input);
    copy
}

/// Members and admins among nodes 1 to 4.
fn roles(s: &Scene) -> Vec<(bool, bool)> {
    let l = s.ledger();
    (1..=4)
        .map(|n| (l.is_member(&p(n)), l.is_admin(&p(n))))
        .collect()
}

#[test]
fn only_the_creator_freezes() {
    // given: the creator took the role of 2, which had given 3 the role
    let mut s = granted_three();
    s.revoke(10, p(1), p(2));
    // when: an admin in force froze 2 with the right removal
    s.freeze(10, p(4), p(2), p(1), &[]);
    // then: the live records count
    assert!(frozen(&s).is_empty());
    assert!(three_is_admin(&s));
}

#[test]
fn a_removal_by_another_admin_binds_a_freeze_of_the_creator() {
    let mut s = granted_three();
    s.revoke(10, p(4), p(2)).freeze(10, p(1), p(2), p(4), &[]);
    assert!(!three_is_admin(&s));
}

/// `forged` adds records and freezes of former admins; the roles stay those of `clean`.
fn changes_nothing(clean: &Scene, forged: impl Fn(&mut Scene)) {
    let mut other = records_of(clean);
    other.load_freezes(&clean.input());
    forged(&mut other);
    assert_eq!(roles(&other), roles(clean));
}

/// The excluded admin 4 brings itself back through a freeze of 5 at second `at`.
fn returns_at(at: u64) -> impl Fn(&mut Scene) {
    move |s| {
        let items = [d(21, Admit, 4), d(22, Grant, 4)];
        s.revoke(at, p(4), p(5))
            .freeze(at, p(4), p(5), p(4), &items);
    }
}

#[test]
fn an_excluded_admin_does_not_return_by_a_freeze() {
    let mut clean = two_admins();
    clean.exclude(20, p(1), p(4));
    changes_nothing(&clean, returns_at(23));
    // the creator took the role of 5 and froze it
    clean
        .revoke(30, p(1), p(5))
        .freeze(30, p(1), p(5), p(1), &[]);
    changes_nothing(&clean, returns_at(40));
}

#[test]
fn an_outsider_does_not_void_a_freeze_of_the_creator() {
    let mut clean = two_admins();
    clean
        .revoke(10, p(1), p(2))
        .freeze(10, p(1), p(2), p(1), &[])
        .exclude(20, p(1), p(4));
    changes_nothing(&clean, |s| {
        s.grant(5, p(2), p(3))
            .freeze(30, p(4), p(5), p(4), &[d(15, Grant, 2)]);
    });
}

#[test]
fn the_creator_does_not_freeze_itself() {
    // given: the creator left, so a freeze of it has a removal
    let mut s = two_admins();
    s.grant(5, p(1), p(3)).leave(20, p(1));
    // when
    s.freeze(20, p(1), p(1), p(1), &[d(20, AclKind::Exclude, 1)]);
    // then
    assert!(three_is_admin(&s));
}

#[test]
fn the_freeze_of_a_creator_that_left_stands() {
    let mut s = granted_three();
    s.revoke(10, p(1), p(2))
        .leave(20, p(1))
        .freeze(10, p(1), p(2), p(1), &[]);
    assert!(!three_is_admin(&s));
}

#[test]
fn only_the_earliest_of_the_broken_freezes_is_dropped() {
    // given: nobody removed 2, and 2 took the role of 3
    let mut s = members();
    s.grant(2, p(1), p(2))
        .grant(3, p(1), p(3))
        .grant(5, p(3), p(4))
        .revoke(20, p(2), p(3));
    // when: the freeze of 2 hides that removal, so both freezes lack their removal
    s.freeze(10, p(1), p(2), p(1), &[])
        .freeze(20, p(1), p(3), p(2), &[]);
    // then: without the freeze of 2 the freeze of 3 stands
    let frozen = s.ledger().standing.frozen;
    assert_eq!(frozen.keys().copied().collect::<Vec<_>>(), [p(3)]);
    assert!(!s.ledger().is_admin(&p(4)));
}

#[test]
fn a_stale_freeze_does_not_cancel_a_later_one() {
    // given: the creator took the role of 2, 3 gave it back, 2 took the role of 3
    let mut clean = Scene::new(p(1));
    for n in 2..=4 {
        clean.admit(1, p(1), p(n));
    }
    clean
        .grant(2, p(1), p(3))
        .grant(3, p(1), p(2))
        .revoke(10, p(1), p(2))
        .freeze(10, p(1), p(2), p(1), &[])
        .grant(12, p(3), p(2))
        .revoke(20, p(2), p(3))
        .freeze(20, p(1), p(3), p(2), &[d(12, Grant, 2)]);
    assert!(clean.ledger().is_admin(&p(2)));
    assert!(!clean.ledger().is_admin(&p(3)));
    let mut other = records_of(&clean);
    other.load_freezes(&clean.input());
    // when: 3 withdraws and forges records
    other.revoke(15, p(3), p(2)).exclude(16, p(3), p(4));
    // then
    assert_eq!(roles(&other), roles(&clean));
}

#[test]
fn a_freeze_of_an_admin_is_dropped_before_one_without_a_removal() {
    // given: 2 took the role of 3, which had given 4 the role
    let mut s = members();
    s.grant(2, p(1), p(2))
        .grant(3, p(1), p(3))
        .grant(5, p(3), p(4))
        .revoke(20, p(2), p(3))
        .leave(25, p(3));
    // when: the freeze of 2, an admin in force, has the later time
    s.freeze(20, p(1), p(3), p(2), &[])
        .freeze(30, p(1), p(2), p(1), &[]);
    // then: it goes first, and the freeze of 3 stands
    assert_eq!(frozen(&s), BTreeSet::from([p(3)]));
    assert!(!s.ledger().is_admin(&p(4)));
}

#[test]
fn a_departure_in_a_freeze_keeps_the_decisions_before_it() {
    let mut s = members();
    s.grant(2, p(1), p(2)).leave(10, p(2));
    let items = [d(5, Grant, 3), d(10, AclKind::Exclude, 2)];
    s.freeze(10, p(1), p(2), p(2), &items);
    assert!(three_is_admin(&s));
    assert!(!s.ledger().is_member(&p(2)));
}

#[test]
fn a_late_leave_counts_when_the_freeze_removes_another_node() {
    let mut s = members();
    s.grant(2, p(1), p(2)).revoke(10, p(1), p(2));
    s.freeze(10, p(1), p(2), p(1), &[d(6, AclKind::Exclude, 5)]);
    s.leave(30, p(2));
    assert!(!s.ledger().is_member(&p(5)));
    assert!(!s.ledger().is_member(&p(2)));
}

#[test]
fn frozen_input_order_does_not_matter() {
    let mut s = two_admins();
    s.revoke(10, p(1), p(5)).revoke(10, p(1), p(2));
    s.freeze(10, p(4), p(5), p(4), &[d(6, Admit, 7)])
        .freeze(10, p(1), p(5), p(1), &[d(6, Admit, 6)])
        .freeze(10, p(1), p(2), p(1), &[]);
    let input = s.input();
    let expected = s.ledger();
    let powers = input.powers[input.powers.len() - 4..].to_vec();
    let fixed = &input.powers[..input.powers.len() - 4];
    let mut votes = input.votes.clone();
    votes.reverse();
    for freezes in permutations(&input.freezes) {
        for tail in permutations(&powers) {
            let shuffled = TallyInput {
                powers: tail.iter().chain(fixed).copied().collect(),
                votes: votes.clone(),
                freezes: freezes.clone(),
                ..input.clone()
            };
            assert_eq!(tally(&shuffled), expected);
        }
    }
}
