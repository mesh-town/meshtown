//! The Managed-network rule of the invite verdict: only records written by admins count, and the used
//! mark of a former admin still counts for the invites issued while it had the role.
//!
//! What it does: filters the issue and redemption-mark records of one secret by author and turns them
//! into a verdict; an issue counts only if an admin wrote it on behalf of an admin, otherwise `NotAdmin`.
//! Value layout of an issue record: v1 is `postcard(IssueRecord)`; v2 is the same with `v = 2` followed by the
//! 32-byte id of the issuer. Readers of the plain record ignore the tail.
//! What it doesn't do: no document access (`invite::store::Ledger` reads the records).
//! Links: called by `Ledger::verdict` when it gets `RecordAuthors`; the invite server and the node build
//! them from the tally of the member list.

use std::collections::{BTreeMap, BTreeSet};

use super::hold_wire::HOLD_SKEW_SECS;
use super::store::{decide, IssueRecord, IssueVerdict};
use crate::members::access::tally;
use crate::transport::net::{PeerId, ReplicaEntry};

/// Whose invite records count.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RecordAuthors {
    /// The admins now: their issue records, used marks and claims count.
    pub admins: BTreeSet<PeerId>,
    /// The former admins and the end of their role, in Unix microseconds: their used marks count for the
    /// invites issued before that end.
    pub former: BTreeMap<PeerId, u64>,
}

impl RecordAuthors {
    /// The authors by the tally of the member list. A former admin with no known end of the role
    /// gets `u64::MAX`.
    pub fn of(ledger: &tally::Ledger) -> Self {
        let standing = &ledger.standing;
        let lost = standing.lost.iter().map(|(p, (_, at))| (*p, *at));
        let frozen = standing.frozen.iter().map(|(p, f)| (*p, f.at_micros));
        let hidden = standing.hidden.iter().map(|p| (*p, u64::MAX));
        let mut former = BTreeMap::new();
        for (peer, end) in lost.chain(frozen).chain(hidden) {
            let known = former.entry(peer).or_insert(end);
            *known = end.max(*known);
        }
        former.retain(|p, _| !ledger.admins.contains(p));
        RecordAuthors {
            admins: ledger.admins.clone(),
            former,
        }
    }

    /// Whether the used mark of `author` counts for an invite made at `made_unix` (`None` — no counted
    /// issue record).
    fn mark_counts(&self, author: &PeerId, made_unix: Option<u64>) -> bool {
        if self.admins.contains(author) {
            return true;
        }
        let Some((end, made)) = self.former.get(author).zip(made_unix) else {
            return false;
        };
        made <= (end / 1_000_000).saturating_add(HOLD_SKEW_SECS)
    }
}

/// `made_unix` of each issue record; an empty or invalid value gives `None`.
pub(super) fn made_of(issued: &[ReplicaEntry]) -> Vec<Option<u64>> {
    issued.iter().map(read_made).collect()
}

fn read_made(entry: &ReplicaEntry) -> Option<u64> {
    let rec: IssueRecord = postcard::from_bytes(&entry.value).ok()?;
    Some(rec.made_unix)
}

/// Version of an issue record that carries the issuer's id after the record.
pub(super) const ISSUE_V_ISSUER: u8 = 2;

/// The stored value of an issue record. `None` gives the plain v1 encoding; `Some(issuer)` gives the record
/// with version `ISSUE_V_ISSUER` followed by the 32 bytes of the issuer's id (older readers drop that tail).
pub(super) fn issue_value(rec: &IssueRecord, issuer: Option<PeerId>) -> postcard::Result<Vec<u8>> {
    let Some(issuer) = issuer else {
        return postcard::to_stdvec(rec);
    };
    let tagged = IssueRecord {
        v: ISSUE_V_ISSUER,
        ..rec.clone()
    };
    let mut bytes = postcard::to_stdvec(&tagged)?;
    bytes.extend(postcard::to_stdvec(&issuer)?);
    Ok(bytes)
}

/// The issuer named by a v2 issue record; a v1 record, another version or an unreadable value gives `None`.
pub(super) fn issuer_of(value: &[u8]) -> Option<PeerId> {
    let (rec, tail) = postcard::take_from_bytes::<IssueRecord>(value).ok()?;
    if rec.v != ISSUE_V_ISSUER {
        return None;
    }
    postcard::from_bytes::<PeerId>(tail).ok()
}

/// Whether an issue record counts in a Managed network: an admin wrote it on behalf of an admin.
pub(super) fn by_admin(entry: &ReplicaEntry, admins: &BTreeSet<PeerId>) -> bool {
    admins.contains(&entry.author)
        && issuer_of(&entry.value).is_some_and(|issuer| admins.contains(&issuer))
}

/// The verdict from the records that count. An issue record counts only if an admin wrote it and it
/// names an admin as the issuer (v2); v1 records do not count. Issues exist but none counts — `NotAdmin`.
/// The oldest counted `made_unix` says whether the used mark of a former admin counts.
pub(super) fn admin_verdict(
    issued: &[ReplicaEntry],
    used: &[ReplicaEntry],
    authors: &RecordAuthors,
    now_unix: u64,
) -> IssueVerdict {
    let theirs: Vec<ReplicaEntry> = issued
        .iter()
        .filter(|e| by_admin(e, &authors.admins))
        .cloned()
        .collect();
    let oldest = made_of(&theirs).into_iter().flatten().min();
    let marked = used.iter().any(|e| authors.mark_counts(&e.author, oldest));
    if !marked && theirs.is_empty() && !issued.is_empty() {
        return IssueVerdict::NotAdmin;
    }
    decide(&made_of(&theirs), marked, now_unix)
}
