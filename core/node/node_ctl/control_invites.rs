//! Open invites for the page: the bodies of `NodeControl::open_invites`, `relabel_invite` and `revoke_invite`
//! for `NodeCtl`. The decision who may ask, edit and revoke is made here; the records are read and written by
//! `invite::open`.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use crate::config::config_file::prune;
use crate::invite::open::{OpenInvite, Relabel, Revoke};
use crate::invite::store::Ledger;
use crate::invite::{RecordAuthors, INVITE_TTL_SECS};
use crate::members::access::view::Verdicts;
use crate::members::membership::Members;
use crate::node::output::say;
use crate::node::RunningNode;
use crate::transport::net::PeerId;
use crate::transport::net_mainline::unix_now;
use crate::web_gui::{ActionError, InviteRow, InvitesFuture, InvitesReply, MemberError};

use super::state::NodeCtl;

impl NodeCtl {
    pub(super) fn open_invites_impl(&self) -> InvitesFuture {
        match self.running_node_for_read() {
            Ok(node) => Box::pin(async move { serve(&node, None).await }),
            Err(e) => failed(MemberError::Action(e)),
        }
    }

    pub(super) fn relabel_invite_impl(
        &self,
        hash: String,
        for_whom: Option<String>,
    ) -> InvitesFuture {
        self.edit_invites(Edit::Label(hash, for_whom))
    }

    pub(super) fn revoke_invite_impl(&self, hash: String) -> InvitesFuture {
        self.edit_invites(Edit::Revoke(hash))
    }

    fn edit_invites(&self, edit: Edit) -> InvitesFuture {
        match self.running_node_for_action() {
            Ok(node) => Box::pin(async move { serve(&node, Some(edit)).await }),
            Err(e) => failed(MemberError::Action(e)),
        }
    }
}

fn failed(e: MemberError) -> InvitesFuture {
    Box::pin(async move { Err(e) })
}

/// The change to make before the list is read.
pub(super) enum Edit {
    /// The invite hash and the new note.
    Label(String, Option<String>),
    /// The invite hash.
    Revoke(String),
}

async fn serve(node: &RunningNode, edit: Option<Edit>) -> Result<InvitesReply, MemberError> {
    let store = Ledger::of(&node.domains);
    let kept = node.kept_invites_path.as_deref();
    list_for(
        &store,
        &node.members,
        node.access.view.verdicts(),
        (edit, kept),
    )
    .await
}

pub(super) fn refused(code: &'static str, message: &str) -> MemberError {
    MemberError::Refused {
        code,
        message: message.to_string(),
    }
}

pub(super) fn internal(e: anyhow::Error) -> MemberError {
    MemberError::Action(ActionError::Internal(format!("{e:#}")))
}

/// The viewer and the authors whose records count, or `not_admin` when the viewer is not one.
pub(super) fn admins_of(v: Option<&Arc<Verdicts>>) -> Result<(PeerId, RecordAuthors), MemberError> {
    let not_admin = || refused("not_admin", "only admins can do this in this town");
    let v = v.ok_or_else(not_admin)?;
    if !v.ledger.is_admin(&v.me) {
        return Err(not_admin());
    }
    Ok((v.me, RecordAuthors::of(&v.ledger)))
}

/// The list for an admin, after the optional edit.
pub(super) async fn list_for(
    store: &Ledger,
    members: &Members,
    verdicts: Option<Arc<Verdicts>>,
    (edit, kept): (Option<Edit>, Option<&Path>),
) -> Result<InvitesReply, MemberError> {
    let (me, admins) = admins_of(verdicts.as_ref())?;
    let now = unix_now();
    if let Some(edit) = edit {
        apply(store, edit, now, &admins).await?;
    }
    let open = store.open(now, Some(&admins)).await.map_err(internal)?;
    let kept = kept_hashes(kept, &open, me, now);
    let rows = open.iter().map(|o| row_of(o, me, members, &kept));
    Ok(InvitesReply {
        invites: rows.collect(),
    })
}

async fn apply(
    store: &Ledger,
    edit: Edit,
    now: u64,
    admins: &RecordAuthors,
) -> Result<(), MemberError> {
    match edit {
        Edit::Label(hash, note) => {
            let done = store.relabel(&hash, note.as_deref(), now, Some(admins));
            relabel_result(done.await.map_err(internal)?)
        }
        Edit::Revoke(hash) => {
            let done = store.revoke(&hash, now, Some(admins));
            revoke_result(done.await.map_err(internal)?)
        }
    }
}

/// Drops the kept strings of invites that are no longer open (or are not ours) and returns the hashes that
/// still have one. A file failure is logged without the strings and leaves nothing kept.
fn kept_hashes(path: Option<&Path>, open: &[OpenInvite], me: PeerId, now: u64) -> BTreeSet<String> {
    let Some(path) = path else {
        return BTreeSet::new();
    };
    let own = open.iter().filter(|o| o.issuer == Some(me));
    let own: BTreeSet<String> = own.map(|o| o.hash.clone()).collect();
    match prune(path, &own, now) {
        Ok(()) => crate::config::config_file::kept_hashes(path),
        Err(e) => {
            say("node", format!("kept invites not pruned: {e}"));
            BTreeSet::new()
        }
    }
}

fn relabel_result(r: Relabel) -> Result<(), MemberError> {
    match r {
        Relabel::Done => Ok(()),
        Relabel::NotFound => Err(gone()),
        Relabel::NotIssuer => Err(refused(
            "not_issuer",
            "only the admin who made this invite can rename it",
        )),
    }
}

fn revoke_result(r: Revoke) -> Result<(), MemberError> {
    match r {
        Revoke::Done => {
            say("invite", "an invite was revoked".to_string());
            Ok(())
        }
        Revoke::NotFound => Err(gone()),
    }
}

fn gone() -> MemberError {
    MemberError::Action(ActionError::NotFound(
        "someone used this invite, an admin revoked it, or it expired".to_string(),
    ))
}

fn row_of(o: &OpenInvite, me: PeerId, members: &Members, kept: &BTreeSet<String>) -> InviteRow {
    InviteRow {
        hash: o.hash.clone(),
        for_whom: o.for_whom.clone(),
        made_unix: o.made_unix,
        expires_unix: o.made_unix.saturating_add(INVITE_TTL_SECS),
        issuer: o.issuer.map(|p| p.to_string()),
        issuer_name: o.issuer.and_then(|p| members.name_of(p)),
        mine: o.issuer == Some(me),
        kept: o.issuer == Some(me) && kept.contains(&o.hash),
    }
}

#[cfg(test)]
#[path = "control_invites_tests.rs"]
mod tests;
