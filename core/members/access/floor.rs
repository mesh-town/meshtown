//! The earliest time of a new list record: a record must not be earlier than the records it replaces.
//!
//! What it does: `Standing` keeps the record times that the tally counted; `floor` picks the earliest
//! time of the next own record from them.
//! What it doesn't do: no counting of records (`managed` fills `Standing`), no writing (`record_io`).

use std::collections::BTreeMap;

use crate::transport::net::PeerId;

use super::record::AclKind;

/// Times in Unix microseconds of the counted admissions, grants, revocations and exclusions.
/// Witnesses and records about the creator are not included.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Standing {
    /// The last time of a record about the node.
    pub latest: BTreeMap<PeerId, u64>,
    /// The time of the record that gave the node the admin role.
    pub admin_since: BTreeMap<PeerId, u64>,
    /// The last time of a record that the node wrote.
    pub decided: BTreeMap<PeerId, u64>,
}

impl Standing {
    /// The earliest time of a record of `kind` about `subject` that `me` writes now.
    pub fn floor(&self, me: PeerId, kind: AclKind, subject: PeerId) -> u64 {
        let about = time_of(&self.latest, &subject);
        let role = time_of(&self.admin_since, &me);
        let own = self.own_decisions(me, subject);
        about
            .max(role)
            .max(own)
            .saturating_add(step(me, kind, subject))
    }

    /// A record about the own node must also keep the decisions that the node made before.
    fn own_decisions(&self, me: PeerId, subject: PeerId) -> u64 {
        if subject != me {
            return 0;
        }
        time_of(&self.decided, &me)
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
