//! Which records move the times that bound a new record, through the whole tally.

use std::collections::BTreeMap;

use super::super::support::Scene;
use crate::members::access::floor::Standing;
use crate::members::access::record::AclKind;
use crate::transport::net::contract::pid;
use crate::transport::net::PeerId;

const SECOND: u64 = 1_000_000;
/// A second in the year 2099.
const FAR: u64 = 4_070_908_800;

fn root() -> PeerId {
    pid(1)
}

fn admin() -> PeerId {
    pid(2)
}

fn plain() -> PeerId {
    pid(3)
}

fn x() -> PeerId {
    pid(4)
}

fn at(times: &BTreeMap<PeerId, u64>, p: PeerId) -> Option<u64> {
    times.get(&p).map(|t| t / SECOND)
}

/// The root makes `admin` an admin and admits `plain` and `x`.
fn scene() -> Scene {
    let mut s = Scene::new(root());
    s.admit(1, root(), admin())
        .grant(2, root(), admin())
        .admit(3, root(), plain())
        .admit(3, root(), x());
    s
}

fn standing_of(s: &Scene) -> Standing {
    s.ledger().standing
}

#[test]
fn a_plain_member_does_not_move_the_floor() {
    // given
    let base = standing_of(&scene());
    let mut s = scene();
    // when: a plain member writes, and an admin writes a witness and a record about the creator
    s.admit(FAR, plain(), pid(9))
        .grant(FAR, plain(), x())
        .revoke(FAR, plain(), admin())
        .exclude(FAR, plain(), x())
        .witness(FAR, admin(), x())
        .admit(FAR, admin(), root())
        .exclude(FAR, admin(), root());
    // then
    assert_eq!(standing_of(&s), base);
}

#[test]
fn a_record_voided_by_an_exclusion_does_not_move_the_floor() {
    // given: the admin admits `pid(9)` and is excluded later
    let mut s = scene();
    s.admit(5, admin(), pid(9)).exclude(9, root(), admin());
    // then: only the exclusion counts
    let standing = standing_of(&s);
    assert_eq!(at(&standing.latest, pid(9)), None);
    assert_eq!(at(&standing.decided, admin()), None);
    assert_eq!(at(&standing.latest, admin()), Some(9));
}

#[test]
fn a_pinned_exclusion_moves_the_floor() {
    // given: the admin excludes `x`, then the root excludes the admin
    let mut s = scene();
    s.exclude(5, admin(), x()).exclude(9, root(), admin());
    // then
    let standing = standing_of(&s);
    assert_eq!(at(&standing.latest, x()), Some(5));
    assert_eq!(at(&standing.decided, admin()), Some(5));
}

#[test]
fn a_repeated_grant_does_not_move_admin_since() {
    // given: the role is given at second 2 and again at second 9
    let mut s = scene();
    s.grant(9, root(), admin());
    // then
    let standing = standing_of(&s);
    assert_eq!(at(&standing.admin_since, admin()), Some(2));
    assert_eq!(at(&standing.latest, admin()), Some(9));
}

#[test]
fn a_role_given_again_moves_admin_since() {
    // given: the role is given at second 2, taken at second 5 and given at second 9
    let mut s = scene();
    s.revoke(5, root(), admin()).grant(9, root(), admin());
    // then
    assert_eq!(at(&standing_of(&s).admin_since, admin()), Some(9));
}

#[test]
fn the_removals_hold_what_is_in_force() {
    // given: the admin removes `x` and takes no role; a plain member and a departure also write
    let mut s = scene();
    s.exclude(5, admin(), x())
        .revoke(6, admin(), plain())
        .exclude(7, plain(), admin())
        .revoke(7, plain(), admin())
        .exclude(8, plain(), plain());
    // when: the creator removes the admin
    s.exclude(9, root(), admin());
    // then: the pinned exclusion stays, the revocation is void, the departure is not a removal
    let removals = standing_of(&s).removals;
    let held: BTreeMap<_, _> = removals.iter().map(|(k, t)| (*k, t / SECOND)).collect();
    let want = [
        ((root(), AclKind::Exclude, admin()), 9),
        ((admin(), AclKind::Exclude, x()), 5),
    ];
    assert_eq!(held, BTreeMap::from(want));
}
