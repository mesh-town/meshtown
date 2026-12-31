//! The fields of `Standing` about former admins.

use std::collections::BTreeSet;

use super::support::Scene;
use crate::members::access::floor::Standing;
use crate::members::access::freeze::Decision;
use crate::members::access::record::AclKind::{self, Admit, Exclude, Grant};
use crate::transport::net::contract::pid;
use crate::transport::net::PeerId;

const SECOND: u64 = 1_000_000;

fn p(n: u8) -> PeerId {
    pid(n)
}

fn decision(at: u64, kind: AclKind, subject: u8) -> Decision {
    Decision {
        ts_micros: at * SECOND,
        kind,
        subject: p(subject),
    }
}

/// The creator admits nodes 2 to 5 and gives 2 the role at second 2.
fn base() -> Scene {
    let mut s = Scene::new(p(1));
    for n in 2..=5 {
        s.admit(1, p(1), p(n));
    }
    s.grant(2, p(1), p(2));
    s
}

fn standing(s: &Scene) -> Standing {
    s.ledger().standing
}

#[test]
fn a_role_lost_with_its_granter_is_hidden() {
    // given: 2 gave 3 the role, and the creator excluded 2
    let mut s = base();
    s.grant(5, p(2), p(3)).exclude(9, p(1), p(2));
    // then: 3 is not an admin and no record took the role from it
    let got = standing(&s);
    assert!(!s.ledger().is_admin(&p(3)));
    assert_eq!(got.hidden, BTreeSet::from([p(3)]));
    assert_eq!(
        got.decisions.keys().copied().collect::<Vec<_>>(),
        sorted([1, 2, 3])
    );
}

fn sorted<const N: usize>(nodes: [u8; N]) -> Vec<PeerId> {
    let set: BTreeSet<PeerId> = nodes.into_iter().map(p).collect();
    set.into_iter().collect()
}

#[test]
fn a_leave_dated_before_the_grant_is_hidden() {
    let mut s = base();
    s.grant(5, p(1), p(3)).leave(4, p(3));
    let got = standing(&s);
    assert!(!got.lost.contains_key(&p(3)));
    assert_eq!(got.hidden, BTreeSet::from([p(3)]));
}

#[test]
fn a_leave_dated_before_a_grant_of_a_former_admin_is_hidden() {
    let mut s = base();
    s.grant(5, p(2), p(3)).leave(4, p(3)).revoke(9, p(1), p(2));
    assert_eq!(standing(&s).hidden, BTreeSet::from([p(3)]));
}

#[test]
fn plain_members_and_admins_are_not_hidden() {
    let mut s = base();
    s.grant(3, p(1), p(3)).revoke(9, p(1), p(3)).leave(4, p(4));
    assert!(standing(&s).hidden.is_empty());
}

#[test]
fn lost_names_who_took_the_role_and_when() {
    let mut s = base();
    s.grant(3, p(1), p(3))
        .grant(4, p(1), p(4))
        .grant(5, p(1), p(5))
        .revoke(9, p(1), p(2))
        .exclude(10, p(1), p(3))
        .leave(11, p(4))
        .revoke(12, p(1), p(5))
        .grant(13, p(1), p(5));
    let got = standing(&s);
    let lost: Vec<(PeerId, (PeerId, u64))> = got.lost.into_iter().collect();
    let mut expected = vec![
        (p(2), (p(1), 9 * SECOND)),
        (p(3), (p(1), 10 * SECOND)),
        (p(4), (p(4), 11 * SECOND)),
    ];
    expected.sort();
    assert_eq!(lost, expected);
}

#[test]
fn frozen_holds_only_freezes_in_force() {
    let mut s = base();
    s.grant(3, p(1), p(3)).revoke(9, p(1), p(2));
    s.freeze(9, p(1), p(2), p(1), &[])
        .freeze(9, p(1), p(3), p(1), &[]);
    let got = standing(&s);
    assert_eq!(got.frozen.keys().copied().collect::<Vec<_>>(), [p(2)]);
    assert_eq!(got.frozen[&p(2)].at_micros, 9 * SECOND);
}

#[test]
fn decisions_of_a_frozen_admin_are_its_freeze() {
    let mut s = base();
    s.admit(3, p(2), p(6)).revoke(9, p(1), p(2));
    let items = [(5, Exclude, p(3)), (4, Admit, p(7))];
    s.freeze(9, p(1), p(2), p(1), &items);
    let got = standing(&s);
    let expected = [decision(4, Admit, 7), decision(5, Exclude, 3)];
    assert_eq!(got.decisions[&p(2)], expected);
}

#[test]
fn a_frozen_node_without_a_role_has_its_decisions() {
    let mut s = base();
    s.exclude(9, p(1), p(3));
    s.freeze(9, p(1), p(3), p(1), &[(5, Admit, p(7))]);
    assert_eq!(standing(&s).decisions[&p(3)], [decision(5, Admit, 7)]);
}

#[test]
fn a_departure_is_an_exclusion_of_itself() {
    let mut s = base();
    s.close(3, p(2)).leave(9, p(2));
    let expected = [decision(3, AclKind::Close, 2), decision(9, Exclude, 2)];
    assert_eq!(standing(&s).decisions[&p(2)], expected);
}

#[test]
fn decisions_skip_witnesses_and_plain_members() {
    let mut s = base();
    s.admit(3, p(2), p(6))
        .witness(4, p(2), p(7))
        .admit(5, p(2), p(1))
        .grant(6, p(3), p(4));
    let got = standing(&s);
    assert_eq!(got.decisions[&p(2)], [decision(3, Admit, 6)]);
    assert!(!got.decisions.contains_key(&p(3)));
    assert_eq!(got.decisions[&p(1)].last(), Some(&decision(2, Grant, 2)));
}

#[test]
fn a_frozen_hidden_admin_is_not_hidden() {
    let mut s = base();
    s.grant(5, p(2), p(3))
        .exclude(9, p(1), p(2))
        .exclude(10, p(1), p(3));
    s.freeze(10, p(1), p(3), p(1), &[]);
    assert!(standing(&s).hidden.is_empty());
}

#[test]
fn a_role_given_by_a_dropped_freeze_is_hidden() {
    // given: nobody removed 2, so its freeze does not stand
    let mut s = base();
    // when
    s.freeze(5, p(1), p(2), p(1), &[(3, Grant, p(3))]);
    // then
    assert_eq!(standing(&s).hidden, BTreeSet::from([p(3)]));
}

#[test]
fn the_closing_of_the_creator_is_its_decision() {
    let mut s = base();
    s.close(9, p(1));
    let got = standing(&s);
    assert_eq!(
        got.decisions[&p(1)].last(),
        Some(&decision(9, AclKind::Close, 1))
    );
}

#[test]
fn decisions_are_in_the_order_of_a_freeze() {
    let mut s = base();
    s.grant(7, p(2), p(4)).exclude(7, p(2), p(3));
    let expected = [decision(7, Exclude, 3), decision(7, Grant, 4)];
    assert_eq!(standing(&s).decisions[&p(2)], expected);
}

#[test]
fn a_frozen_revocation_counts() {
    let mut s = base();
    s.grant(3, p(1), p(3)).revoke(9, p(1), p(2));
    s.freeze(9, p(1), p(2), p(1), &[(5, AclKind::Revoke, p(3))]);
    assert!(!s.ledger().is_admin(&p(3)));
}

#[test]
fn a_former_admin_keeps_its_decisions() {
    let mut s = base();
    s.admit(3, p(2), p(6)).revoke(9, p(1), p(2));
    assert_eq!(standing(&s).decisions[&p(2)], [decision(3, Admit, 6)]);
}

#[test]
fn a_grant_by_a_plain_member_hides_nobody() {
    let mut s = base();
    s.grant(3, p(5), p(4)).leave(4, p(4));
    assert!(standing(&s).hidden.is_empty());
}

#[test]
fn a_grant_to_a_stranger_hides_nobody() {
    let mut s = base();
    s.grant(3, p(1), p(6));
    assert!(standing(&s).hidden.is_empty());
}
