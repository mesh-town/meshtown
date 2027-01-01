//! The used mark of a former admin: it counts for the invites issued while the node had the role. The
//! authors come from the real tally of a small network that `root` created.

use std::collections::BTreeMap;

use super::*;
use crate::invite::hold_wire::HOLD_SKEW_SECS;
use crate::members::access::freeze::Freeze;
use crate::members::access::record::{encode, key_for, tally_input, AclKind, AclValue, Via};
use crate::members::access::tally::{tally, Ledger as Members};

/// The authors after `root` gave `third` the role and then wrote or saw `last`, at second `at`.
fn authors_after(at: u64, last: &[(PeerId, AclKind)]) -> RecordAuthors {
    let root = admin();
    let mut records = vec![
        record(root, AclKind::Admit, third(), NOW - 2000),
        record(root, AclKind::Grant, third(), NOW - 1999),
    ];
    for (i, (author, kind)) in last.iter().enumerate() {
        records.push(record(*author, *kind, third(), at + i as u64));
    }
    RecordAuthors::of(&tally(&tally_input(root, root, &records).0))
}

fn record(author: PeerId, kind: AclKind, subject: PeerId, at: u64) -> ReplicaEntry {
    let value = encode(&AclValue {
        kind,
        subject,
        via: match kind {
            AclKind::Admit => Via::Invite,
            _ => Via::None,
        },
        made_unix: at,
        note: String::new(),
    });
    ReplicaEntry {
        author,
        key: key_for(kind, &subject),
        value: Bytes::from(value),
        ts_micros: at * 1_000_000,
    }
}

/// An invite of the root made at `made`, marked used by `third`.
async fn marked_by_third(made: u64) -> Rig {
    let rig = setup().await;
    rig.given_issue_by(admin(), made);
    rig.given_used_by(third());
    rig
}

/// `third` as a former admin whose role ended at second `end`.
fn former_until(end: u64) -> RecordAuthors {
    RecordAuthors {
        admins: [admin()].into(),
        former: BTreeMap::from([(third(), end * 1_000_000)]),
    }
}

async fn assert_still_used(last: &[(PeerId, AclKind)]) {
    let authors = authors_after(NOW - 5, last);
    assert!(!authors.admins.contains(&third()), "the role is not gone");
    assert!(authors.former.contains_key(&third()));
    let rig = marked_by_third(NOW - 50).await;
    assert_eq!(rig.when_judged_by(&authors).await, IssueVerdict::Used);
}

#[tokio::test]
async fn used_mark_of_a_demoted_admin_still_counts() {
    assert_still_used(&[(admin(), AclKind::Revoke)]).await;
}

#[tokio::test]
async fn used_mark_of_a_removed_admin_still_counts() {
    assert_still_used(&[(admin(), AclKind::Exclude)]).await;
}

#[tokio::test]
async fn used_mark_of_a_departed_admin_still_counts() {
    assert_still_used(&[(third(), AclKind::Exclude)]).await;
}

#[test]
fn an_admin_again_is_not_a_former_admin() {
    let authors = authors_after(
        NOW - 5,
        &[(admin(), AclKind::Revoke), (admin(), AclKind::Grant)],
    );
    assert!(authors.admins.contains(&third()));
    assert!(authors.former.is_empty());
}

#[tokio::test]
async fn used_mark_of_a_former_admin_does_not_spend_a_later_invite() {
    let authors = authors_after(NOW - 1000, &[(admin(), AclKind::Revoke)]);
    let rig = marked_by_third(NOW - 10).await;
    assert_eq!(rig.when_judged_by(&authors).await, IssueVerdict::Grant);
}

#[tokio::test]
async fn invite_at_the_clock_margin_after_the_role_end_is_used() {
    let made = NOW - 10;
    let rig = marked_by_third(made).await;
    let authors = former_until(made - HOLD_SKEW_SECS);
    assert_eq!(rig.when_judged_by(&authors).await, IssueVerdict::Used);
}

#[tokio::test]
async fn invite_past_the_clock_margin_is_open() {
    let made = NOW - 10;
    let rig = marked_by_third(made).await;
    let authors = former_until(made - HOLD_SKEW_SECS - 1);
    assert_eq!(rig.when_judged_by(&authors).await, IssueVerdict::Grant);
}

#[tokio::test]
async fn mark_of_a_stranger_does_not_count_next_to_a_former_admin() {
    let rig = setup().await;
    rig.given_issue_by(admin(), NOW - 10);
    rig.given_used_by(stranger());
    let got = rig.when_judged_by(&former_until(NOW)).await;
    assert_eq!(got, IssueVerdict::Grant);
}

#[tokio::test]
async fn mark_of_a_former_admin_without_an_issue_is_unknown() {
    let rig = setup().await;
    rig.given_used_by(third());
    let got = rig.when_judged_by(&former_until(NOW)).await;
    assert_eq!(got, IssueVerdict::Unknown);
}

#[tokio::test]
async fn invite_spent_by_a_former_admin_is_not_listed_as_open() {
    let rig = marked_by_third(NOW - 10).await;
    let open = rig.ledger.open(NOW, Some(&former_until(NOW))).await;
    assert!(open.unwrap().is_empty());
}

#[test]
fn authors_read_every_list_of_former_admins() {
    // given: a hand-made tally; the root is an admin that a list still names
    let mut ledger = Members::empty();
    ledger.admins.insert(admin());
    let standing = &mut ledger.standing;
    standing.lost.insert(third(), (admin(), 5));
    standing.hidden.insert(stranger());
    standing.hidden.insert(admin());
    let freeze = Freeze {
        author: admin(),
        subject: pid(14),
        by: admin(),
        at_micros: 7,
        items: Vec::new(),
    };
    standing.frozen.insert(pid(14), freeze);
    // when
    let authors = RecordAuthors::of(&ledger);
    // then
    let want = BTreeMap::from([(third(), 5), (stranger(), u64::MAX), (pid(14), 7)]);
    assert_eq!(authors.former, want);
}

#[tokio::test]
async fn the_oldest_issue_record_decides() {
    // given: two counted records, one before the end of the role and one after the clock margin
    let end = NOW - 700;
    let rig = setup().await;
    rig.given_issue_by(admin(), end - 10);
    rig.given_issue_by(pid(14), end + HOLD_SKEW_SECS + 10);
    rig.given_used_by(third());
    let mut authors = former_until(end);
    authors.admins.insert(pid(14));
    // then
    assert_eq!(rig.when_judged_by(&authors).await, IssueVerdict::Used);
}

#[test]
fn the_latest_end_of_the_role_counts() {
    for (lost, frozen) in [(5, 7), (7, 5)] {
        // given: one node in both lists
        let mut ledger = Members::empty();
        ledger.standing.lost.insert(third(), (admin(), lost));
        let freeze = Freeze {
            author: admin(),
            subject: third(),
            by: admin(),
            at_micros: frozen,
            items: Vec::new(),
        };
        ledger.standing.frozen.insert(third(), freeze);
        // then
        assert_eq!(RecordAuthors::of(&ledger).former[&third()], 7);
    }
}
