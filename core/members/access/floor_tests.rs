//! Tests of `Standing::floor`: the earliest time of a new record by kind and subject.

use super::*;
use crate::transport::net::contract::pid;

/// Me is `pid(1)`, the other node is `pid(2)`.
fn standing(latest: u64, admin_since: u64, decided: u64) -> Standing {
    let mut s = Standing::default();
    for p in [pid(1), pid(2)] {
        s.latest.insert(p, latest);
    }
    s.admin_since.insert(pid(1), admin_since);
    s.decided.insert(pid(1), decided);
    s
}

fn of_other(s: &Standing, kind: AclKind) -> u64 {
    s.floor(pid(1), kind, pid(2))
}

fn of_myself(s: &Standing, kind: AclKind) -> u64 {
    s.floor(pid(1), kind, pid(1))
}

#[test]
fn admissions_and_grants_are_one_later() {
    let s = standing(10, 5, 0);
    assert_eq!(of_other(&s, AclKind::Admit), 11);
    assert_eq!(of_other(&s, AclKind::Grant), 11);
}

#[test]
fn exclusions_revocations_and_closing_may_share_the_instant() {
    let s = standing(10, 5, 0);
    assert_eq!(of_other(&s, AclKind::Exclude), 10);
    assert_eq!(of_other(&s, AclKind::Revoke), 10);
    assert_eq!(of_myself(&s, AclKind::Close), 10);
}

#[test]
fn giving_up_the_own_role_is_one_later() {
    let s = standing(10, 5, 0);
    assert_eq!(of_myself(&s, AclKind::Revoke), 11);
}

#[test]
fn the_time_of_my_role_bounds_a_record_about_another_node() {
    let s = standing(3, 7, 0);
    assert_eq!(of_other(&s, AclKind::Exclude), 7);
}

#[test]
fn my_decisions_bound_only_a_record_about_myself() {
    let s = standing(3, 5, 20);
    assert_eq!(of_other(&s, AclKind::Exclude), 5);
    assert_eq!(of_myself(&s, AclKind::Exclude), 20);
    assert_eq!(of_myself(&s, AclKind::Close), 20);
}

#[test]
fn nothing_known_gives_only_the_step() {
    let s = Standing::default();
    assert_eq!(of_other(&s, AclKind::Exclude), 0);
    assert_eq!(of_other(&s, AclKind::Admit), 1);
}

#[test]
fn the_first_time_leaves_out_the_records_about_the_subject() {
    let s = standing(100, 5, 20);
    let first = |kind, subject| s.first_floor(pid(1), kind, subject);
    assert_eq!(first(AclKind::Exclude, pid(2)), 5);
    assert_eq!(first(AclKind::Revoke, pid(2)), 5);
    assert_eq!(first(AclKind::Revoke, pid(1)), 21);
    assert_eq!(first(AclKind::Close, pid(1)), 20);
}
