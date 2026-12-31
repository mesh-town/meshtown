//! The repeat of a spent invite on the owner path of the invite server.
//!
//! What it does: when the verdict on the invite is "used", checks whether this same owner is already a member
//! that an admin let in; if so, hands out the network key again, so a lost reply does not lock the owner out.
//! What it doesn't do: it writes no record and no mark; an excluded owner and any other owner keep the verdict.
//! Links: `invite::server_owner` calls `repeat_of`; the `admit` record is written by `invite::proof`.

use std::collections::BTreeSet;

use crate::invite::server::InviteServer;
use crate::invite::server_owner_admit::serves;
use crate::invite::wire::RedeemCode;
use crate::members::access::record::{admit_key, decode, AclKind};
use crate::members::access::view::Deny;
use crate::members::network_key::NetworkKey;
use crate::proxy::domains::DomainList;
use crate::transport::net::{live, PeerId, ReplicaEntry};

type Verdict = (RedeemCode, Option<NetworkKey>);

/// Whether the entry is an `admit` record of `owner` written by one of the admins.
fn admits_owner(e: &ReplicaEntry, owner: PeerId, admins: &BTreeSet<PeerId>) -> bool {
    admins.contains(&e.author)
        && decode(&e.value).is_ok_and(|v| v.kind == AclKind::Admit && v.subject == owner)
}

impl InviteServer {
    /// The verdict, or the key again when the invite is spent and the same owner is a member of the network.
    pub(super) async fn repeat_of(
        &self,
        list: &DomainList,
        owner: PeerId,
        verdict: Verdict,
    ) -> Verdict {
        if verdict.0 != RedeemCode::Used || self.is_excluded(owner) {
            return verdict;
        }
        if !self.still_a_member(list, owner).await {
            return verdict;
        }
        match self.admitted_by_admin(list, owner).await {
            true => (RedeemCode::Ok, Some(self.reply_secret.clone())),
            false => verdict,
        }
    }

    /// Whether the document shows the owner as a member of a network that this server serves.
    async fn still_a_member(&self, list: &DomainList, owner: PeerId) -> bool {
        let Ok(now) = self.counted(list).await else {
            return false;
        };
        serves(&now, list.me()) && now.is_member(&owner)
    }

    fn is_excluded(&self, owner: PeerId) -> bool {
        matches!(self.access.check(owner), Err(Deny::Excluded))
    }

    /// Whether the shared document holds a live `admit` record of `owner` written by an admin.
    async fn admitted_by_admin(&self, list: &DomainList, owner: PeerId) -> bool {
        let Some(admins) = self.record_authors() else {
            return false;
        };
        let key = admit_key(&owner);
        let Ok(found) = list.shared_replica().scan(&key).await else {
            return false;
        };
        live(found)
            .iter()
            .any(|e| e.key == key && admits_owner(e, owner, &admins))
    }
}
