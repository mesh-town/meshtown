//! Which nodes get a dial, by the list of the town and the last refusal. The member of the rig always answers.

use std::collections::{BTreeMap, BTreeSet};

use super::*;
use crate::members::access::tally::{Admission, Exclusion, Ledger};
use crate::members::access::view::{Deny, Side, Verdicts};

/// A town of the reader (1) and the member (2).
fn town() -> Verdicts {
    let ledger = Ledger {
        admitted: BTreeSet::from([pid(1), pid(2)]),
        ..Ledger::empty()
    };
    Verdicts {
        me: pid(1),
        ledger: Arc::new(ledger),
        blocks: BTreeSet::new(),
    }
}

fn town_without(gone: PeerId) -> Verdicts {
    let mut v = town();
    let removal = Exclusion::removed(pid(3), 10);
    Arc::make_mut(&mut v.ledger).excluded = BTreeMap::from([(gone, removal)]);
    v
}

fn town_left_by_the_reader() -> Verdicts {
    let mut v = town();
    let leave = Exclusion::left(pid(1), 10);
    Arc::make_mut(&mut v.ledger).excluded = BTreeMap::from([(pid(1), leave)]);
    v
}

fn blocked_here() -> Verdicts {
    Verdicts {
        blocks: BTreeSet::from([pid(2)]),
        ..town()
    }
}

fn waiting() -> Verdicts {
    let mut v = town();
    let ledger = Arc::make_mut(&mut v.ledger);
    ledger.admitted.remove(&pid(2));
    ledger.admissions = BTreeMap::from([(pid(2), Admission { label: None })]);
    v
}

/// A member that serves its log, and a reader with this list.
fn rig_with(list: Verdicts, connected: bool) -> Rig {
    let mut rig = rig(Some(script(&[1, 0], b"text", true)));
    if !connected {
        rig.members = Members::default();
    }
    rig.members.access().publish(list);
    rig
}

async fn refused(rig: &Rig, why: LogDialError, case: &str) {
    assert_eq!(rig.read(limits()).await.err(), Some(why), "{case}");
    assert_eq!(rig.calls.load(Ordering::SeqCst), 0, "connections: {case}");
}

#[tokio::test]
async fn a_node_without_access_is_denied_without_a_dial() {
    let cases = [
        ("blocked", blocked_here as fn() -> Verdicts),
        ("removed", || town_without(pid(2))),
        ("waiting", waiting),
        ("reader left", town_left_by_the_reader),
    ];
    for (case, list) in cases {
        for connected in [true, false] {
            let rig = rig_with(list(), connected);
            refused(&rig, LogDialError::DeniedByMe, case).await;
        }
    }
}

#[tokio::test]
async fn a_member_with_access_and_no_link_is_offline() {
    let rig = rig_with(town(), false);
    refused(&rig, LogDialError::Offline, "no link").await;
}

#[tokio::test]
async fn a_member_with_access_and_a_link_gives_its_log() {
    let rig = rig_with(town(), true);
    let rx = rig.read(limits()).await.expect("a log");
    assert_eq!(all(rx).await, b"text");
}

#[tokio::test]
async fn a_removed_reader_is_denied_by_the_member() {
    let rig = rig_with(town_without(pid(1)), false);
    refused(&rig, LogDialError::DeniedByMember, "removed reader").await;
}

#[tokio::test]
async fn a_member_that_refused_the_reader_denies_it() {
    for deny in [Deny::Excluded, Deny::Refused, Deny::Unlisted] {
        let rig = rig_with(town(), false);
        rig.members.access().note_refusal(pid(2), Side::Them, deny);
        refused(&rig, LogDialError::DeniedByMember, deny.code()).await;
    }
}

#[tokio::test]
async fn other_refusals_leave_the_member_offline() {
    let rig = rig_with(town(), false);
    let access = rig.members.access();
    access.note_refusal(pid(3), Side::Them, Deny::Refused);
    access.note_refusal(pid(2), Side::Me, Deny::Blocked);
    refused(&rig, LogDialError::Offline, "other refusals").await;
}

#[tokio::test]
async fn a_new_link_clears_the_refusal() {
    let rig = rig_with(town(), false);
    let access = rig.members.access();
    access.note_refusal(pid(2), Side::Them, Deny::Refused);
    rig.members.add_verified_conn(pid(2));
    rig.members.remove_verified_conn(pid(2));
    refused(&rig, LogDialError::Offline, "after a link").await;
}
