//! Which freezes are in force and what they change in the ledger.

use std::collections::BTreeSet;

use super::support::Scene;
use crate::members::access::freeze::Decision;
use crate::members::access::record::AclKind::{self, Admit, Exclude, Grant};
use crate::members::access::tally::Ledger;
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

/// The creator admits nodes 2 to 5 at second 1 and gives 2 the role at second 2.
fn base() -> Scene {
    let mut s = Scene::new(p(1));
    for n in 2..=5 {
        s.admit(1, p(1), p(n));
    }
    s.grant(2, p(1), p(2));
    s
}

/// Members and admins among nodes 1 to 9.
fn roles(l: &Ledger) -> (BTreeSet<PeerId>, BTreeSet<PeerId>) {
    let nodes = (1..=9).map(pid);
    let members = nodes.clone().filter(|n| l.is_member(n)).collect();
    (members, nodes.filter(|n| l.is_admin(n)).collect())
}

fn member(s: &Scene, n: u8) -> bool {
    s.ledger().is_member(&p(n))
}

/// The freeze of 2 by the creator changes nothing against `clean`; without it the roles differ.
fn void_with_freeze(clean: &Scene, forged: impl Fn(&mut Scene), freeze: impl Fn(&mut Scene)) {
    let mut bare = base_of(clean);
    forged(&mut bare);
    assert_ne!(roles(&bare.ledger()), roles(&clean.ledger()));
    freeze(&mut bare);
    assert_eq!(roles(&bare.ledger()), roles(&clean.ledger()));
}

fn base_of(s: &Scene) -> Scene {
    let input = s.input();
    let mut copy = Scene::new(input.root);
    copy.load(&input);
    copy
}

#[test]
fn demoted_admin_backdated_grant_is_void() {
    let mut clean = base();
    clean.revoke(10, p(1), p(2));
    void_with_freeze(
        &clean,
        |s| {
            s.grant(5, p(2), p(3));
        },
        |s| {
            s.freeze(10, p(1), p(2), p(1), &[]);
        },
    );
}

#[test]
fn excluded_admin_backdated_exclusion_is_void() {
    let mut clean = base();
    clean.exclude(10, p(1), p(2));
    void_with_freeze(
        &clean,
        |s| {
            s.exclude(5, p(2), p(3));
        },
        |s| {
            s.freeze(10, p(1), p(2), p(1), &[]);
        },
    );
}

#[test]
fn withdrawal_by_a_demoted_admin_does_not_lift_the_exclusion() {
    // given: 2 excluded 3 and lost the role; then it withdrew the exclusion
    let mut s = base();
    s.revoke(10, p(1), p(2));
    assert!(member(&s, 3));
    // when
    s.freeze(10, p(1), p(2), p(1), &[d(5, Exclude, 3)]);
    // then
    assert!(!member(&s, 3));
}

/// 2 gave 3 the role, and a freeze of 2 with nothing in it takes that grant away.
fn granted_three() -> Scene {
    let mut s = base();
    s.grant(5, p(2), p(3));
    s
}

fn three_is_admin(s: &Scene) -> bool {
    s.ledger().is_admin(&p(3))
}

#[test]
fn freeze_without_the_removal_is_void() {
    let mut s = granted_three();
    s.freeze(10, p(1), p(2), p(1), &[]);
    assert!(three_is_admin(&s));
}

#[test]
fn freeze_naming_another_author_of_the_removal_is_void() {
    let mut s = granted_three();
    s.revoke(10, p(1), p(2)).freeze(10, p(1), p(2), p(4), &[]);
    assert!(three_is_admin(&s));
    // a plain member wrote the removal that the freeze names
    let mut plain = granted_three();
    plain
        .revoke(10, p(4), p(2))
        .revoke(20, p(1), p(2))
        .freeze(10, p(1), p(2), p(4), &[]);
    assert!(three_is_admin(&plain));
}

#[test]
fn a_pinned_exclusion_binds_a_freeze() {
    // given: 4 excluded 2, and the creator excluded 4 later
    let mut s = granted_three();
    s.grant(3, p(1), p(4))
        .exclude(10, p(4), p(2))
        .exclude(11, p(1), p(4));
    // when
    s.freeze(10, p(1), p(2), p(4), &[]);
    // then
    assert!(s.ledger().standing.frozen.contains_key(&p(2)));
}

#[test]
fn a_freeze_of_a_departure_stands() {
    let mut s = granted_three();
    s.leave(10, p(2))
        .freeze(10, p(1), p(2), p(2), &[d(10, Exclude, 2)]);
    assert!(!three_is_admin(&s));
}

#[test]
fn a_late_leave_does_not_bind_a_freeze() {
    // given: the freeze names the departure of 2 but does not hold it
    let mut s = granted_three();
    s.leave(10, p(2)).freeze(10, p(1), p(2), p(2), &[]);
    // then: the live records count
    assert!(three_is_admin(&s));
}

#[test]
fn a_role_taken_at_the_time_of_the_grant_keeps_the_freeze() {
    let mut s = base();
    s.grant(5, p(1), p(3))
        .revoke(5, p(1), p(3))
        .freeze(5, p(1), p(3), p(1), &[]);
    let frozen = s.ledger().standing.frozen;
    assert_eq!(frozen.keys().copied().collect::<Vec<_>>(), [p(3)]);
}

#[test]
fn a_freeze_of_an_admin_is_void() {
    // given: 2 is the last admin, so its own revocation takes nothing
    let mut s = base();
    s.leave(8, p(1))
        .revoke(10, p(2), p(2))
        .admit(12, p(2), p(6));
    // when
    s.freeze(10, p(1), p(2), p(2), &[d(10, AclKind::Revoke, 2)]);
    // then
    assert!(member(&s, 6));
}

#[test]
fn freeze_of_a_later_removal_is_void() {
    let mut s = granted_three();
    s.revoke(10, p(1), p(2)).freeze(11, p(1), p(2), p(1), &[]);
    assert!(three_is_admin(&s));
}

#[test]
fn freeze_of_an_earlier_time_of_the_removal_stands() {
    let mut s = granted_three();
    s.revoke(10, p(1), p(2)).freeze(9, p(1), p(2), p(1), &[]);
    assert!(!three_is_admin(&s));
}

#[test]
fn freeze_from_the_first_term_is_void() {
    // given: 2 lost the role, got it again and then gave 3 the role
    let mut s = base();
    s.revoke(5, p(1), p(2))
        .grant(6, p(1), p(2))
        .grant(7, p(2), p(3))
        .revoke(10, p(1), p(2));
    // when: only the freeze of the first removal is there
    s.freeze(5, p(1), p(2), p(1), &[]);
    // then: the live records count
    assert!(three_is_admin(&s));
}

#[test]
fn role_given_again_makes_the_freeze_void() {
    // given: the removal stays in the records, and 2 is an admin again
    let mut s = granted_three();
    s.revoke(10, p(1), p(2))
        .grant(12, p(1), p(2))
        .freeze(10, p(1), p(2), p(1), &[]);
    assert!(three_is_admin(&s));
    // the role was given again and then taken by another record
    let mut again = granted_three();
    again
        .grant(12, p(1), p(2))
        .revoke(14, p(1), p(2))
        .revoke(10, p(1), p(2))
        .freeze(10, p(1), p(2), p(1), &[]);
    assert!(three_is_admin(&again));
}

#[test]
fn a_grant_after_the_removal_voids_the_freeze_of_a_former_admin() {
    let mut s = granted_three();
    s.revoke(10, p(1), p(2))
        .grant(12, p(1), p(2))
        .leave(14, p(2))
        .freeze(10, p(1), p(2), p(1), &[]);
    assert!(three_is_admin(&s));
}

#[test]
fn late_leave_of_a_frozen_admin_binds_only_itself() {
    // given: 2 gave 3 the role, lost its own role and left with an early time
    let mut s = base();
    s.revoke(10, p(1), p(2)).leave(3, p(2));
    // when
    s.freeze(10, p(1), p(2), p(1), &[d(5, Grant, 3)]);
    // then: the grant of the freeze stands, and 2 is out
    assert!(three_is_admin(&s));
    assert!(!member(&s, 2));
    assert_eq!(s.ledger().excluded[&p(2)].at_micros, 3_000_000);
}

#[test]
fn a_rewritten_leave_does_not_move_a_frozen_leave() {
    let mut s = base();
    s.revoke(10, p(1), p(2)).leave(30, p(2));
    s.freeze(10, p(1), p(2), p(1), &[d(8, Exclude, 2)]);
    assert_eq!(s.ledger().excluded[&p(2)].at_micros, 8_000_000);
}

#[test]
fn a_frozen_leave_replaces_the_live_one() {
    // given: the network closed before the departure that the freeze holds
    let mut s = base();
    s.revoke(5, p(1), p(2)).close(9, p(1)).leave(30, p(2));
    // when
    s.freeze(5, p(1), p(2), p(1), &[d(12, Exclude, 2)]);
    // then: the live departure does not count
    assert!(member(&s, 2));
}

#[test]
fn a_decision_of_a_freeze_counts_like_a_record() {
    let mut s = base();
    s.revoke(10, p(1), p(2));
    let items = [(5, Admit, p(6))];
    s.freeze(10, p(1), p(2), p(1), &items);
    assert!(member(&s, 6));
    let froze = &s.ledger().standing.frozen[&p(2)];
    let admit = Decision {
        ts_micros: 5_000_000,
        kind: Admit,
        subject: p(6),
    };
    assert_eq!(froze.items, [admit]);
}
