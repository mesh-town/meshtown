//! Tests of the open-invite list and note edit of `NodeCtl` (`control_invites.rs`): who may ask, and how the
//! outcomes of the edit map to page errors. The ledger sits on an in-memory replica; the viewer's verdicts are made by hand.

use std::collections::BTreeSet;

use bytes::Bytes;

use super::super::control_invites_text::text_for;
use super::*;
use crate::config::config_file::{keep, kept_hashes};
use crate::invite::store::{issue_record, IssueRecord, ISSUE_PREFIX};
use crate::members::access::tally::Ledger as Roles;
use crate::members::access::view::AccessView;
use crate::proxy::domains::DomainList;
use crate::transport::net::facade::test_support::{pid, secret};
use crate::transport::net::mem::{MemSync, MemSyncNet};
use crate::transport::net::sync_backend::{SyncCtx, REPLICA_DOMAINS, REPLICA_NET};
use crate::transport::net::ReplicaEntry;
use crate::web_gui::InviteText;

#[path = "control_invites_revoke_tests.rs"]
mod revoke;

const H1: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";

#[tokio::test]
async fn admin_gets_open_invites() {
    // given: our own invite and another admin's
    let rig = setup(true).await;
    rig.given_issue(rig.me, H1, Some("Anna"));
    rig.given_issue(pid(3), &"ab".repeat(32), None);
    // when
    let reply = rig.when_listed(None).await.unwrap();
    // then
    assert_eq!(reply.invites.len(), 2);
    let own = reply.invites.iter().find(|r| r.hash == H1).unwrap();
    assert!(own.mine);
    assert_eq!(own.for_whom.as_deref(), Some("Anna"));
    assert_eq!(own.issuer, Some(rig.me.to_string()));
    let other = reply.invites.iter().find(|r| r.hash != H1).unwrap();
    assert!(!other.mine);
}

#[tokio::test]
async fn non_admin_is_refused_as_not_admin() {
    // given: the viewer is not an admin
    let rig = setup(false).await;
    rig.given_issue(rig.me, H1, None);
    // when
    let list = rig.when_listed(None).await.unwrap_err();
    let edit = rig.when_listed(Some((H1, Some("x")))).await.unwrap_err();
    // then
    for err in [list, edit] {
        assert!(
            matches!(
                err,
                MemberError::Refused {
                    code: "not_admin",
                    ..
                }
            ),
            "{err:?}"
        );
    }
}

#[tokio::test]
async fn not_issuer_maps_to_refused() {
    // given: the invite was made by another admin
    let rig = setup(true).await;
    rig.given_issue(pid(3), H1, Some("Theirs"));
    // when
    let err = rig.when_listed(Some((H1, Some("Mine")))).await.unwrap_err();
    // then
    assert!(
        matches!(
            err,
            MemberError::Refused {
                code: "not_issuer",
                ..
            }
        ),
        "{err:?}"
    );
}

#[tokio::test]
async fn not_found_maps_to_action_not_found() {
    // given: no such invite
    let rig = setup(true).await;
    // when
    let err = rig.when_listed(Some((H1, Some("x")))).await.unwrap_err();
    // then
    assert!(
        matches!(&err, MemberError::Action(ActionError::NotFound(m))
            if m == "someone used this invite, an admin revoked it, or it expired"),
        "{err:?}"
    );
}

/// A fresh path for the kept-invites file of one test.
fn kept_file() -> std::path::PathBuf {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("mesh-ctl-kept-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("kept-invites.json")
}

#[tokio::test]
async fn kept_is_true_only_for_own_kept_rows() {
    // given: our invite with a kept string, our invite without one, another admin's with a record
    let rig = setup(true).await;
    let other = "ab".repeat(32);
    let third = "cd".repeat(32);
    rig.given_issue(rig.me, H1, None);
    rig.given_issue(rig.me, &third, None);
    rig.given_issue(pid(3), &other, None);
    rig.given_kept(H1);
    rig.given_kept(&other);
    // when
    let reply = rig.when_listed(None).await.unwrap();
    // then
    let kept = |h: &str| reply.invites.iter().find(|r| r.hash == h).unwrap().kept;
    assert_eq!((kept(H1), kept(&third), kept(&other)), (true, false, false));
    assert!(!kept_hashes(rig.kept.as_deref().unwrap()).contains(&other));
}

#[tokio::test]
async fn listing_prunes_used_invites() {
    // given: a kept string whose invite is no longer open
    let rig = setup(true).await;
    rig.given_issue(rig.me, H1, None);
    rig.given_kept(H1);
    rig.given_kept(&"ef".repeat(32));
    // when
    rig.when_listed(None).await.unwrap();
    // then
    let path = rig.kept.as_deref().unwrap();
    assert_eq!(kept_hashes(path), BTreeSet::from([H1.to_string()]));
}

#[tokio::test]
async fn listing_keeps_a_kept_invite_made_after_the_open_list_was_read() {
    // given: a kept string made after the open list was read, so its invite is not in that list
    let rig = setup(true).await;
    rig.given_fresh_kept(H1);
    // when
    rig.when_listed(None).await.unwrap();
    // then
    let path = rig.kept.as_deref().unwrap();
    assert_eq!(kept_hashes(path), BTreeSet::from([H1.to_string()]));
}

#[tokio::test]
async fn text_is_given_only_for_own_open_kept_invite() {
    // given: our open kept invite, another admin's open kept one, and a kept one that is not open at all
    let rig = setup(true).await;
    let (other, used) = ("ab".repeat(32), "cd".repeat(32));
    rig.given_issue(rig.me, H1, None);
    rig.given_kept(H1);
    rig.given_issue(pid(3), &other, None);
    rig.given_kept(&other);
    rig.given_kept(&used);
    // when: asked without reading the list first (a listing would prune the records)
    let path = rig.kept.as_deref();
    let own = rig.ask(H1, path).await.unwrap();
    let foreign = rig.ask(&other, path).await.unwrap_err();
    let unused = rig.ask(&used, path).await.unwrap_err();
    let no_file = rig.ask(H1, None).await.unwrap_err();
    // then
    assert_eq!(own.text, "invite-text");
    let gone = |e: &MemberError| match e {
        MemberError::Action(ActionError::NotFound(m)) => m.clone(),
        other => panic!("{other:?}"),
    };
    assert_eq!(gone(&foreign), gone(&unused));
    assert_eq!(gone(&foreign), gone(&no_file));
    // and: a viewer who is not an admin is refused
    let rig = setup(false).await;
    rig.given_kept(H1);
    let err = text_for(&rig.store, Some(rig.verdicts()), rig.kept.as_deref(), H1).await;
    assert!(matches!(
        err,
        Err(MemberError::Refused {
            code: "not_admin",
            ..
        })
    ));
}

struct Rig {
    store: crate::invite::store::Ledger,
    replica: std::sync::Arc<crate::transport::net::mem::MemReplica>,
    members: Members,
    me: PeerId,
    admin: bool,
    kept: Option<std::path::PathBuf>,
    _keep: (std::sync::Arc<MemSyncNet>, std::sync::Arc<MemSync>),
}

async fn setup(admin: bool) -> Rig {
    let net = MemSyncNet::new();
    let backend = net.backend(SyncCtx {
        secret: secret(2),
        network_seed: [9; 32],
        store_dir: None,
    });
    let shared = backend.replica_mem(REPLICA_NET).unwrap();
    let own = backend.replica_mem(REPLICA_DOMAINS).unwrap();
    let list = DomainList::open(shared.clone(), own).await.unwrap();
    let store = crate::invite::store::Ledger::of(&list);
    Rig {
        me: store.me(),
        store,
        replica: shared,
        members: Members::with_access(AccessView::pending()),
        admin,
        kept: Some(kept_file()),
        _keep: (net, backend),
    }
}

impl Rig {
    /// A v2 issue record of `issuer`, written by the issuer, made a minute ago.
    fn given_issue(&self, issuer: PeerId, hash: &str, who: Option<&str>) {
        let made = unix_now() - 60;
        let rec = IssueRecord {
            v: 2,
            ..issue_record(made, who)
        };
        let mut value = postcard::to_stdvec(&rec).unwrap();
        value.extend(postcard::to_stdvec(&issuer).unwrap());
        self.replica.put_raw(ReplicaEntry {
            author: issuer,
            key: format!("{ISSUE_PREFIX}{hash}").into_bytes(),
            value: Bytes::from(value),
            ts_micros: made * 1_000_000,
        });
    }

    async fn ask(
        &self,
        hash: &str,
        path: Option<&std::path::Path>,
    ) -> Result<InviteText, MemberError> {
        text_for(&self.store, Some(self.verdicts()), path, hash).await
    }

    fn given_kept(&self, hash: &str) {
        let dealt = crate::invite::Dealt::without_holders("invite-text".to_string());
        let path = self.kept.as_deref().unwrap();
        keep(path, hash, unix_now() - 60, &dealt).unwrap();
    }

    fn given_fresh_kept(&self, hash: &str) {
        let dealt = crate::invite::Dealt::without_holders("invite-text".to_string());
        keep(self.kept.as_deref().unwrap(), hash, unix_now() + 5, &dealt).unwrap();
    }

    fn verdicts(&self) -> Arc<Verdicts> {
        let mut roles = Roles::empty();
        roles.admins = BTreeSet::from([pid(3)]);
        if self.admin {
            roles.admins.insert(self.me);
        }
        Arc::new(Verdicts {
            me: self.me,
            ledger: Arc::new(roles),
            blocks: BTreeSet::new(),
        })
    }

    async fn when_listed(
        &self,
        edit: Option<(&str, Option<&str>)>,
    ) -> Result<InvitesReply, MemberError> {
        let edit = edit.map(|(h, n)| Edit::Label(h.to_string(), n.map(str::to_string)));
        list_for(
            &self.store,
            &self.members,
            Some(self.verdicts()),
            (edit, self.kept.as_deref()),
        )
        .await
    }
}

#[test]
fn a_demoted_admin_is_a_former_author() {
    // given: the viewer is an admin, `pid(4)` lost the role
    let me = pid(2);
    let mut ledger = Roles::empty();
    ledger.admins.insert(me);
    ledger.standing.lost.insert(pid(4), (me, 5));
    let verdicts = Arc::new(Verdicts {
        me,
        ledger: Arc::new(ledger),
        blocks: Default::default(),
    });
    // when
    let (_, authors) = admins_of(Some(&verdicts)).unwrap();
    // then
    assert_eq!(authors.former.get(&pid(4)), Some(&5));
}
