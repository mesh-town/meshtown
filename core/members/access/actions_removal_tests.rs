//! A removal and a closing are not postponed by the records of the removed node, and an action that
//! the list does not show is refused.

use super::support::*;
use crate::members::access::actions::{ActionRefusal, MemberAction};
use crate::members::access::record::{exclude_key, key_for, revoke_key};
use crate::members::access::record::{AclKind, RECORD_TIME_END_MICROS};
use crate::transport::net::contract::pid;
use crate::transport::net::PeerId;
use MemberAction::{Admit, Close, Exclude, Grant, Revoke};

const DONE: Result<bool, ActionRefusal> = Ok(true);
const REFUSED: Result<bool, ActionRefusal> = Err(ActionRefusal::NoEffect);
/// The last countable microsecond.
const LAST: u64 = RECORD_TIME_END_MICROS - 1;

/// The creator (me), the member and another admin.
fn root_and_admin() -> World {
    let w = setup(Seat::Root);
    w.given_administrator(other_admin());
    w
}

/// The other admin writes an admission of itself and an exclusion of the member at the last time.
fn admin_with_late_records() -> World {
    let w = root_and_admin();
    let admin = other_admin();
    given_micros(&w, LAST, admin, AclKind::Admit, admin);
    given_micros(&w, LAST, admin, AclKind::Exclude, member());
    w
}

/// The other admin raised one more admin, and that node wrote an admission of it at the last time.
fn admin_with_a_late_record_by_its_own_admin() -> World {
    let w = root_and_admin();
    let raised = pid(5);
    w.given_admit(3, other_admin(), raised);
    w.given_record(3, other_admin(), AclKind::Grant, raised);
    given_micros(&w, LAST, raised, AclKind::Admit, other_admin());
    w
}

/// My record under `key` is dated within one hour from now.
async fn assert_written_early(w: &World, key: Vec<u8>) {
    let ts = w.live_ts(&key).await.expect("my record must exist");
    assert!(
        ts < in_an_hour() * 1_000_000,
        "the record is postponed: {ts}"
    );
}

async fn assert_removed_early(w: &World, act: MemberAction, key: Vec<u8>, gone: PeerId) {
    assert_eq!(w.apply(act).await, DONE);
    assert!(w.ledger().is_member(&member()));
    assert!(!w.ledger().is_admin(&gone));
    assert_written_early(w, key).await;
}

#[tokio::test]
async fn a_record_about_itself_does_not_postpone_the_exclusion() {
    let w = admin_with_late_records();
    let admin = other_admin();
    assert_removed_early(&w, Exclude(admin, None), exclude_key(&admin), admin).await;
}

#[tokio::test]
async fn a_record_about_itself_does_not_postpone_the_revocation() {
    let w = admin_with_late_records();
    let admin = other_admin();
    assert_removed_early(&w, Revoke(admin), revoke_key(&admin), admin).await;
}

#[tokio::test]
async fn a_record_by_a_node_that_the_removed_admin_raised_does_not_postpone_it() {
    let w = admin_with_a_late_record_by_its_own_admin();
    let admin = other_admin();
    assert_removed_early(&w, Exclude(admin, None), exclude_key(&admin), admin).await;
}

#[tokio::test]
async fn a_record_by_a_node_that_the_revoked_admin_raised_does_not_postpone_it() {
    let w = admin_with_a_late_record_by_its_own_admin();
    let admin = other_admin();
    assert_removed_early(&w, Revoke(admin), revoke_key(&admin), admin).await;
}

#[tokio::test]
async fn a_record_about_me_does_not_postpone_the_closing() {
    let w = setup(Seat::Admin);
    w.given_administrator(other_admin());
    given_micros(&w, LAST, other_admin(), AclKind::Admit, w.me);
    assert_eq!(w.apply(Close).await, DONE);
    assert!(w.ledger().closed.is_some());
    assert_written_early(&w, key_for(AclKind::Close, &w.me)).await;
}

/// My own record of `kind` at the first uncountable time: a new record lands after it.
fn blocked(kind: AclKind, subject: impl Fn(&World) -> PeerId) -> World {
    let w = root_and_admin();
    let who = subject(&w);
    given_micros(&w, RECORD_TIME_END_MICROS, w.me, kind, who);
    w
}

#[tokio::test]
async fn every_action_without_effect_is_refused() {
    let w = blocked(AclKind::Exclude, |_| member());
    assert_eq!(w.apply(Exclude(member(), None)).await, REFUSED, "exclude");

    let w = blocked(AclKind::Revoke, |_| other_admin());
    assert_eq!(w.apply(Revoke(other_admin())).await, REFUSED, "revoke");

    let w = blocked(AclKind::Close, |w| w.me);
    assert_eq!(w.apply(Close).await, REFUSED, "close");

    let w = root_and_admin();
    given_micros(&w, LAST, other_admin(), AclKind::Revoke, member());
    assert_eq!(w.apply(Grant(member())).await, REFUSED, "grant");
}

#[tokio::test]
async fn grant_after_takeback_outdates_a_revoke_that_counts_only_now() {
    let w = root_and_admin();
    w.given_grant(3, other_admin(), member());
    w.given_record(4, w.me, AclKind::Revoke, member());
    w.given_record(in_an_hour(), member(), AclKind::Revoke, member());
    assert_eq!(w.apply(Grant(member())).await, DONE);
    assert!(w.ledger().is_admin(&member()));
}

#[tokio::test]
async fn a_removal_keeps_its_note_when_it_is_written_again() {
    let w = root_and_admin();
    w.given_admit(in_an_hour(), other_admin(), member());
    let note = Some("bye".to_string());
    assert_eq!(w.apply(Exclude(member(), note)).await, DONE);
    let ledger = w.ledger();
    assert_eq!(ledger.excluded[&member()].reason.as_deref(), Some("bye"));
    assert_eq!(w.apply(Admit(member())).await, DONE);
}
