//! The end of the owner path: the admission of the newcomer and the mark of the invite.
//!
//! What it does: counts the shared document, writes the `admit` record late enough to count, counts the
//! document again and spends the invite only when the server still serves and the newcomer is a member.
//! What it doesn't do: no claims and no rivals (`server_owner`); the record format is `access::record`.
//! Links: `server_owner` calls `admit_and_mark` under its lock; the record is written by `invite::proof`.

use std::collections::BTreeSet;

use super::proof::admit_owner;
use super::server::InviteServer;
use super::server_owner::Verdict;
use super::store::Ledger;
use super::wire::RedeemCode;
use crate::members::access::keep_list::keep_list;
use crate::members::access::record::{tally_input, AclKind, ACL_PREFIX};
use crate::members::access::tally::{tally, Ledger as Votes};
use crate::node::output::say;
use crate::proxy::domains::DomainList;
use crate::transport::net::{NetResult, PeerId};
use crate::transport::net_mainline;

impl InviteServer {
    /// Lets the owner in and spends the invite. A failed or ineffective write leaves the invite unspent.
    pub(super) async fn admit_and_mark(
        &self,
        list: &DomainList,
        ledger: &Ledger,
        hash: &str,
        owner: PeerId,
        admins: &BTreeSet<PeerId>,
    ) -> Verdict {
        let now_unix = net_mainline::unix_now();
        let Ok(before) = self.counted(list).await else {
            return (RedeemCode::Internal, None);
        };
        let me = ledger.me();
        if !serves(&before, me) {
            return not_serving();
        }
        let after =
            (!before.is_member(&owner)).then(|| before.standing.floor(me, AclKind::Admit, owner));
        let after = match self.keep(list, owner, after).await {
            Ok(after) => after,
            Err(verdict) => return verdict,
        };
        if let Err(e) = admit_owner(list, hash, owner, after, now_unix, admins).await {
            say("invite", format!("couldn't write the member record: {e:#}"));
            return (RedeemCode::Internal, None);
        }
        match self.counted(list).await {
            Ok(now) if !serves(&now, me) => not_serving(),
            Ok(now) if now.is_member(&owner) => self.mark(ledger, hash, now_unix).await,
            Ok(_) => refused(),
            Err(_) => (RedeemCode::Internal, None),
        }
    }

    /// Keeps the members, the roles and the removals that a new admission of the owner would cancel.
    /// Gives the earliest time of that admission; `None` — no new one is necessary.
    async fn keep(
        &self,
        list: &DomainList,
        owner: PeerId,
        after: Option<u64>,
    ) -> Result<Option<u64>, Verdict> {
        let Some(not_before) = after else {
            return Ok(None);
        };
        let shared = list.shared_replica();
        let kept = keep_list(&*shared, self.root, AclKind::Admit, owner, not_before).await;
        match kept {
            Ok(Some(earliest)) => Ok(Some(earliest)),
            Ok(None) => Err(refused()),
            Err(e) => {
                say("invite", format!("couldn't keep the list: {e}"));
                Err((RedeemCode::Internal, None))
            }
        }
    }

    /// The list as the shared document has it now; the access view may be behind it.
    pub(super) async fn counted(&self, list: &DomainList) -> NetResult<Votes> {
        let entries = list.shared_replica().scan(ACL_PREFIX).await?;
        Ok(tally(&tally_input(self.root, list.me(), &entries).0))
    }

    async fn mark(&self, ledger: &Ledger, hash: &str, now_unix: u64) -> Verdict {
        match ledger.mark_used(hash, now_unix).await {
            Ok(()) => (RedeemCode::Ok, Some(self.reply_secret.clone())),
            Err(_) => (RedeemCode::Internal, None),
        }
    }
}

/// The server lets nodes in only as an admin of a network that is not closed.
pub(super) fn serves(now: &Votes, me: PeerId) -> bool {
    now.is_admin(&me) && now.closed.is_none()
}

fn not_serving() -> Verdict {
    say(
        "invite",
        "invite not given: this node cannot let nodes in".to_string(),
    );
    (RedeemCode::NotReady, None)
}

fn refused() -> Verdict {
    say(
        "invite",
        "invite not given: the admission did not take effect".to_string(),
    );
    (RedeemCode::Excluded, None)
}
