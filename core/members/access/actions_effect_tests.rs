//! An action takes effect over records written by clocks that run ahead, or it is refused.

use std::sync::atomic::Ordering;
use std::sync::Arc;

use super::support::*;
use crate::members::access::actions::{apply, ActionRefusal, MemberAction};
use crate::members::access::failing_scan::FailingScan;
use crate::members::access::record::{admit_key, grant_key, AclKind, RECORD_TIME_END_MICROS};
use crate::members::access::runtime::Access;
use crate::transport::net::contract::pid;
use MemberAction::{Admit, Close, Exclude, Grant, Leave, Revoke};

const DONE: Result<bool, ActionRefusal> = Ok(true);

/// The root (me) and another admin.
fn root_and_admin() -> World {
    let w = setup(Seat::Root);
    w.given_administrator(other_admin());
    w
}

#[tokio::test]
async fn exclude_outdates_an_admit_from_a_fast_clock() {
    let w = root_and_admin();
    w.given_admit(in_an_hour(), other_admin(), member());
    assert_eq!(w.apply(Exclude(member(), None)).await, DONE);
    assert!(!w.ledger().is_member(&member()));
}

#[tokio::test]
async fn revoke_outdates_a_grant_from_a_fast_clock() {
    let w = root_and_admin();
    w.given_grant(in_an_hour(), other_admin(), member());
    assert_eq!(w.apply(Revoke(member())).await, DONE);
    assert!(!w.ledger().is_admin(&member()));
}

#[tokio::test]
async fn admit_outdates_an_exclusion_from_a_fast_clock() {
    let w = root_and_admin();
    w.given_exclude(in_an_hour(), other_admin(), member());
    assert_eq!(w.apply(Admit(member())).await, DONE);
    assert!(w.ledger().is_member(&member()));
}

#[tokio::test]
async fn grant_outdates_a_revoke_from_a_fast_clock() {
    let w = root_and_admin();
    w.given_grant(3, other_admin(), member());
    w.given_record(in_an_hour(), other_admin(), AclKind::Revoke, member());
    assert_eq!(w.apply(Grant(member())).await, DONE);
    assert!(w.ledger().is_admin(&member()));
}

#[tokio::test]
async fn an_action_outdates_the_grant_of_the_own_role_from_a_fast_clock() {
    // given: my role is given by a clock one hour ahead
    let w = setup(Seat::Member);
    w.given_grant(in_an_hour(), w.root, w.me);
    // when, then: every action of power works
    assert_eq!(w.apply(Exclude(member(), None)).await, DONE, "exclude");
    assert_eq!(w.apply(Admit(member())).await, DONE, "admit");
    assert_eq!(w.apply(Grant(member())).await, DONE, "grant");
    assert_eq!(w.apply(Revoke(member())).await, DONE, "revoke");
    assert_eq!(w.apply(Close).await, DONE, "close");
}

#[tokio::test]
async fn action_without_effect_is_refused() {
    // given: the exclusion stands at the last countable microsecond
    let w = root_and_admin();
    let last = RECORD_TIME_END_MICROS - 1;
    given_micros(&w, last, other_admin(), AclKind::Exclude, pid(8));
    given_micros(&w, 1, other_admin(), AclKind::Admit, pid(8));
    // when
    let got = w.apply(Admit(pid(8))).await;
    // then
    assert_eq!(got, Err(ActionRefusal::NoEffect));
    assert_eq!(w.live_of(w.me, &admit_key(&pid(8))).await, None);
}

#[tokio::test]
async fn grant_after_own_and_foreign_revoke_gives_the_role() {
    let w = root_and_admin();
    w.given_grant(3, w.me, member());
    w.given_record(4, w.me, AclKind::Revoke, member());
    w.given_record(5, other_admin(), AclKind::Revoke, member());
    assert_eq!(w.apply(Grant(member())).await, DONE);
    assert!(w.ledger().is_admin(&member()));
}

#[tokio::test]
async fn grant_after_the_own_revoke_only_withdraws_it() {
    let w = root_and_admin();
    w.given_grant(3, other_admin(), member());
    w.given_record(4, w.me, AclKind::Revoke, member());
    assert_eq!(w.apply(Grant(member())).await, DONE);
    assert!(w.ledger().is_admin(&member()));
    assert_eq!(w.live_of(w.me, &grant_key(&member())).await, None);
}

/// I am an admin and admitted `outsider` by a clock that was one hour ahead.
fn admitted_ahead() -> World {
    let w = setup(Seat::Admin);
    w.given_admit(in_an_hour(), w.me, outsider());
    w
}

#[tokio::test]
async fn leave_keeps_own_decisions_when_the_clock_went_back() {
    let w = admitted_ahead();
    assert_eq!(w.apply(Leave).await, DONE);
    assert!(w.ledger().is_member(&outsider()));
}

#[tokio::test]
async fn giving_up_the_role_keeps_own_decisions_when_the_clock_went_back() {
    let w = admitted_ahead();
    assert_eq!(w.apply(Revoke(w.me)).await, DONE);
    assert!(w.ledger().is_member(&outsider()));
}

#[tokio::test]
async fn a_node_that_waits_to_join_may_leave() {
    let w = build(pid(2));
    assert_eq!(w.apply(Leave).await, DONE);
}

#[tokio::test]
async fn admit_of_a_node_that_left_is_refused() {
    let w = setup(Seat::Admin);
    w.given_leave(3, member());
    assert_eq!(w.apply(Admit(member())).await, Err(ActionRefusal::Left));
    assert_eq!(w.live_of(w.me, &admit_key(&member())).await, None);
}

#[tokio::test]
async fn close_is_written_again_when_the_earlier_one_did_not_count() {
    // given: my close record is older than my role
    let w = setup(Seat::Admin);
    w.given_record(1, w.me, AclKind::Close, w.me);
    // when, then
    assert_eq!(w.apply(Close).await, DONE);
    assert!(w.ledger().closed.is_some());
}

#[tokio::test]
async fn an_own_leave_dated_2100_is_refused_not_unchanged() {
    let w = setup(Seat::Member);
    given_micros(&w, RECORD_TIME_END_MICROS, w.me, AclKind::Exclude, w.me);
    assert_eq!(w.apply(Leave).await, Err(ActionRefusal::NoEffect));
}

#[tokio::test]
async fn a_recompute_that_fails_after_the_write_is_not_an_error() {
    let w = setup(Seat::Root);
    let shared = Arc::new(FailingScan::new(w.shared.clone(), b"", 2));
    let own = w.access.own.clone();
    let members = w.access.members.clone();
    let access = Access::from_parts(w.me, shared.clone(), own, members, w.root);
    assert_eq!(apply(&access, Exclude(member(), None)).await, DONE);
    assert_eq!(shared.matched.load(Ordering::SeqCst), 2);
}
