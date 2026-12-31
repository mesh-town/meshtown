//! The earliest time of a new list record: a record must not be earlier than the records it replaces.
//!
//! What it does: `Standing` keeps the record times that the tally counted; `floor` and `first_floor`
//! pick the earliest time of the next own record from them.
//! What it doesn't do: no counting of records (`managed` fills `Standing`), no writing (`record_io`).

use std::collections::{BTreeMap, BTreeSet};

use crate::transport::net::PeerId;

use super::freeze::{Decision, Freeze};
use super::record::AclKind;

/// What the tally counted, for the next records of an admin. Times are in Unix microseconds. The
/// three time maps hold the counted admissions, grants, revocations and exclusions without witnesses
/// and records about the creator.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Standing {
    /// The last time of a record about the node.
    pub latest: BTreeMap<PeerId, u64>,
    /// The time of the record that gave the node the admin role.
    pub admin_since: BTreeMap<PeerId, u64>,
    /// The last time of a record that the node wrote.
    pub decided: BTreeMap<PeerId, u64>,
    /// The nodes that lost the admin role and do not have it now: who took it and when.
    pub lost: BTreeMap<PeerId, (PeerId, u64)>,
    /// (author, `Exclude` or `Revoke`, subject) -> the time of the last removal or role revocation
    /// in force. A departure is not one of them.
    pub removals: BTreeMap<(PeerId, AclKind, PeerId), u64>,
    /// (`Admit` or `Grant`, node) -> the author and the time of the record that made the node a
    /// member or gave it the role. An entry stays after the node loses it.
    pub additions: BTreeMap<(AclKind, PeerId), (PeerId, u64)>,
    /// (author, `Admit` or `Grant`, subject) -> the time of the last addition in force, with or
    /// without effect.
    pub adding: BTreeMap<(PeerId, AclKind, PeerId), u64>,
    /// The freezes of the creator in force, by the former admin.
    pub frozen: BTreeMap<PeerId, Freeze>,
    /// The decisions of each node that had the admin role or is frozen.
    pub decisions: BTreeMap<PeerId, Vec<Decision>>,
    /// The nodes that had the admin role and are not admins, the creator, frozen or in `lost`.
    pub hidden: BTreeSet<PeerId>,
}

/// `floor` or `first_floor`: the choice of the earliest time for a record.
pub type Floor = fn(&Standing, PeerId, AclKind, PeerId) -> u64;

impl Standing {
    /// The earliest time of a record of `kind` about `subject` that `me` writes now.
    pub fn floor(&self, me: PeerId, kind: AclKind, subject: PeerId) -> u64 {
        time_of(&self.latest, &subject)
            .max(self.own_times(me, subject))
            .saturating_add(step(me, kind, subject))
    }

    /// The same time without the records about the subject: it keeps only what `me` itself needs.
    pub fn first_floor(&self, me: PeerId, kind: AclKind, subject: PeerId) -> u64 {
        self.own_times(me, subject)
            .saturating_add(step(me, kind, subject))
    }

    /// The grant of the own role. A record about the own node must also keep the decisions that the
    /// node made before.
    fn own_times(&self, me: PeerId, subject: PeerId) -> u64 {
        let role = time_of(&self.admin_since, &me);
        if subject != me {
            return role;
        }
        role.max(time_of(&self.decided, &me))
    }
}

fn time_of(times: &BTreeMap<PeerId, u64>, p: &PeerId) -> u64 {
    times.get(p).copied().unwrap_or(0)
}

/// At the same instant an exclusion, a revocation and a closing win; an admission and a grant must be
/// later. A node that gives up its own role must be later than its own exclusion records too.
fn step(me: PeerId, kind: AclKind, subject: PeerId) -> u64 {
    match kind {
        AclKind::Admit | AclKind::Grant => 1,
        AclKind::Revoke if subject == me => 1,
        _ => 0,
    }
}

#[cfg(test)]
#[path = "floor_tests.rs"]
mod tests;
