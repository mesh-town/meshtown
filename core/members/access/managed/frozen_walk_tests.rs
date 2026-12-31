//! Whose freeze is taken: the walk over the grants from the creator.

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

fn member(s: &Scene, n: u8) -> bool {
    s.ledger().is_member(&p(n))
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

/// `a` and `b` take the role of each other and freeze each other.
fn each_freezes_the_other(s: &mut Scene, a: u8, b: u8) {
    s.revoke(20, p(a), p(b))
        .freeze(20, p(a), p(b), p(a), &[])
        .revoke(21, p(b), p(a))
        .freeze(21, p(b), p(a), p(b), &[]);
}

#[test]
fn freeze_by_a_frozen_admin_is_void() {
    // given: 4 gave 3 the role; 2 removed 5 in the live records
    let mut s = two_admins();
    s.grant(5, p(5), p(3))
        .revoke(10, p(1), p(4))
        .revoke(11, p(4), p(5));
    // when: the creator froze 4 without that removal, and 4 froze 5
    s.freeze(10, p(1), p(4), p(1), &[])
        .freeze(11, p(4), p(5), p(4), &[]);
    // then: the records of 5 count
    assert!(three_is_admin(&s));
    // the freeze by 4 would hide the removal that the freeze of 4 names
    let mut hides = two_admins();
    hides
        .grant(5, p(4), p(3))
        .revoke(10, p(5), p(4))
        .freeze(10, p(1), p(4), p(5), &[])
        .revoke(11, p(1), p(5))
        .freeze(11, p(4), p(5), p(1), &[]);
    assert_eq!(frozen(&hides), BTreeSet::from([p(4)]));
    assert!(!three_is_admin(&hides));
}

#[test]
fn nobody_freezes_the_creator() {
    // given: the creator left, so a freeze of it has a removal
    let mut s = two_admins();
    s.grant(5, p(1), p(3)).leave(20, p(1));
    // when
    s.freeze(20, p(2), p(1), p(1), &[d(20, AclKind::Exclude, 1)]);
    // then
    assert!(three_is_admin(&s));
}

#[test]
fn nobody_freezes_itself() {
    let mut s = two_admins();
    s.grant(5, p(2), p(3))
        .leave(10, p(2))
        .freeze(10, p(2), p(2), p(2), &[]);
    assert!(three_is_admin(&s));
    assert!(s.ledger().standing.frozen.is_empty());
}

#[test]
fn a_junior_does_not_freeze_a_senior() {
    // given: 4 got the role after 2 and took the role of 2
    let mut s = two_admins();
    s.grant(5, p(2), p(3)).revoke(10, p(4), p(2));
    // when
    s.freeze(10, p(4), p(2), p(4), &[]);
    // then
    assert!(three_is_admin(&s));
    assert!(s.ledger().standing.frozen.is_empty());
}

#[test]
fn of_two_admins_that_froze_each_other_the_senior_one_wins() {
    // the earlier grant is the senior one
    let mut s = two_admins();
    each_freezes_the_other(&mut s, 2, 4);
    assert_eq!(frozen(&s), BTreeSet::from([p(4)]));
    let mut late = members();
    late.grant(3, p(1), p(4)).grant(5, p(1), p(2));
    each_freezes_the_other(&mut late, 2, 4);
    assert_eq!(frozen(&late), BTreeSet::from([p(2)]));
    // a shorter chain of grants is senior to an earlier grant
    let mut deep = members();
    deep.grant(2, p(1), p(2))
        .grant(3, p(2), p(3))
        .grant(8, p(1), p(4));
    each_freezes_the_other(&mut deep, 3, 4);
    assert_eq!(frozen(&deep), BTreeSet::from([p(3)]));
}

#[test]
fn the_walk_follows_the_grants_of_a_freeze() {
    // given: only the freeze of 2 says that 2 gave 4 the role
    let mut s = members();
    s.grant(2, p(1), p(2))
        .grant(6, p(5), p(3))
        .revoke(10, p(1), p(2))
        .freeze(10, p(1), p(2), p(1), &[d(3, Grant, 4), d(4, Grant, 5)]);
    // when: 4 froze 5
    s.revoke(12, p(4), p(5)).freeze(12, p(4), p(5), p(4), &[]);
    // then
    assert!(!three_is_admin(&s));
}
#[test]
fn freeze_by_a_former_admin_is_void() {
    // given: 2 gave 3 the role; the creator removed 4 without a freeze of 4
    let mut s = two_admins();
    s.grant(5, p(5), p(3))
        .revoke(9, p(4), p(5))
        .revoke(12, p(1), p(4));
    // when: 4 wrote a freeze of 5
    s.freeze(9, p(4), p(5), p(4), &[]);
    // then
    assert!(three_is_admin(&s));
}

#[test]
fn freeze_by_the_creator_that_left_stands() {
    let mut s = granted_three();
    s.revoke(10, p(1), p(2))
        .leave(20, p(1))
        .freeze(10, p(1), p(2), p(1), &[]);
    assert!(!three_is_admin(&s));
}

/// The creator and the admin 4, senior to 5, both took the role of 5.
fn removed_twice() -> Scene {
    let mut s = two_admins();
    s.revoke(10, p(1), p(5)).revoke(11, p(4), p(5));
    s
}

#[test]
fn the_later_freeze_is_taken() {
    let mut s = removed_twice();
    s.freeze(10, p(1), p(5), p(1), &[d(5, Admit, 7)]).freeze(
        11,
        p(4),
        p(5),
        p(4),
        &[d(6, Admit, 6)],
    );
    assert!(member(&s, 6));
    assert!(!member(&s, 7));
}

#[test]
fn at_equal_times_the_senior_author_is_taken() {
    // given: the same time in both freezes; 4 is junior to the creator
    let mut s = two_admins();
    s.revoke(10, p(1), p(5)).revoke(10, p(4), p(5));
    // when
    s.freeze(10, p(4), p(5), p(4), &[d(6, Admit, 7)]).freeze(
        10,
        p(1),
        p(5),
        p(1),
        &[d(6, Admit, 6)],
    );
    // then
    assert!(member(&s, 6));
    assert!(!member(&s, 7));
}

#[test]
fn frozen_input_order_does_not_matter() {
    let mut s = two_admins();
    s.revoke(10, p(1), p(5)).revoke(10, p(4), p(5));
    s.freeze(10, p(4), p(5), p(4), &[d(6, Admit, 7)])
        .freeze(10, p(1), p(5), p(1), &[d(6, Admit, 6)])
        .freeze(12, p(1), p(2), p(1), &[]);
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
