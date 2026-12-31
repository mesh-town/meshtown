//! Tests of the invite server on the owner frame (kind 3) and of its refusal of the old frame (kind 1).
//!
//! The server is a real `InviteServer` over a filled in-memory domain list that holds the issue record
//! of the invite "Masha"; the access view is set per test. What the server must do: prove the owner
//! first, ask the access view, and only then claim the invite; the admit record is written before the key.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use super::*;
use crate::invite::store::{issue_record, IssueVerdict, Ledger};
use crate::members::access::record::{
    admit_key, encode, parse_entry, AclKind, AclValue, Parsed, Via,
};
use crate::members::access::tally::{Exclusion, Ledger as Votes};
use crate::members::access::view::Verdicts;
use crate::transport::net::mem::{MemReplica, MemSync, MemSyncNet};
use crate::transport::net::sync_backend::{SyncCtx, REPLICA_DOMAINS, REPLICA_NET};
use crate::transport::net::{live, Replica, ReplicaEntry};

mod old_frame_refusal {
    use super::*;

    #[tokio::test]
    async fn kind_1_gets_no_reply_and_no_claim() {
        // given: an issued invite and an open access view
        let node = setup_node(admin_view()).await;
        let session = node.fx.when_client_connects().await;
        // when: an old client sends the 33-byte kind 1 frame with the right secret
        let reply = session.when_asks(&old_frame()).await;
        // then: no reply, and the invite is untouched: no claim, no used mark, no admit
        assert!(reply.is_none(), "a reply came to the old frame: {reply:?}");
        node.then_invite_unspent().await;
    }
}

mod owner_frame {
    use super::*;

    #[tokio::test]
    async fn owner_frame_admits_owner_then_burns() {
        // given: an issued invite "Masha"
        let node = setup_node(admin_view()).await;
        // when: the owner presents it
        let reply = node.when_owner_asks(&secret(7)).await;
        // then: the key, the server's own admit of the owner by invite with the note, and the used mark
        assert_key(reply);
        let want = AclValue {
            kind: AclKind::Admit,
            subject: pid(7),
            via: Via::Invite,
            made_unix: 0,
            note: "Masha".into(),
        };
        let got = node
            .admit_of(pid(7))
            .await
            .expect("the owner was not admitted");
        assert_eq!(
            (got.kind, got.subject, got.via, got.note),
            (want.kind, want.subject, want.via, want.note)
        );
        assert_eq!(
            node.count("invite-used/").await,
            1,
            "the invite was not burned"
        );
    }

    #[tokio::test]
    async fn bad_proof_gets_bad_request_and_no_claim() {
        // given: a frame whose signature is damaged
        let node = setup_node(admin_view()).await;
        let mut frame = owner_frame(&secret(7), &issued(), pid(1));
        frame[100] ^= 1;
        let session = node.fx.when_client_connects().await;
        let reply = session.when_asks(&frame).await;
        // then
        assert_refused(reply, RedeemCode::BadRequest);
        node.then_invite_unspent().await;
    }

    #[tokio::test]
    async fn proof_for_other_transport_gets_bad_request() {
        // given: a proof made for another transport id than the one that connects
        let node = setup_node(admin_view()).await;
        let session = node.fx.when_client_connects().await;
        // when: the client replays a frame signed for pid(9)
        let reply = session
            .when_asks(&owner_frame(&secret(7), &issued(), pid(9)))
            .await;
        // then
        assert_refused(reply, RedeemCode::BadRequest);
        node.then_invite_unspent().await;
    }

    #[tokio::test]
    async fn excluded_owner_comes_back_by_the_invite() {
        // given: the owner was excluded from the network
        let node = setup_node(view(&[server_id(), pid(7)], &[pid(7)], &[])).await;
        // when: the excluded owner presents a new invite
        let reply = node.when_owner_asks(&secret(7)).await;
        // then: the key, a fresh admit record and the used mark
        assert_key(reply);
        assert!(node.admit_of(pid(7)).await.is_some(), "no admit record");
        assert_eq!(
            node.count("invite-used/").await,
            1,
            "the invite was not burned"
        );
    }

    #[tokio::test]
    async fn blocked_owner_gets_not_ready() {
        // given: the server blocked this owner locally
        let node = setup_node(view(&[server_id(), pid(7)], &[], &[pid(7)])).await;
        // when / then: a retryable refusal: another holder may decide otherwise
        assert_refused(node.when_owner_asks(&secret(7)).await, RedeemCode::NotReady);
        node.then_invite_unspent().await;
    }

    #[tokio::test]
    async fn server_that_left_gets_not_ready() {
        // given: the server itself is excluded (it left the network)
        let node = setup_node(view(&[server_id()], &[server_id()], &[])).await;
        // when / then: it does not hand out keys, but another holder may
        assert_refused(node.when_owner_asks(&secret(7)).await, RedeemCode::NotReady);
        node.then_invite_unspent().await;
    }

    #[tokio::test]
    async fn pending_view_gets_not_ready_within_read_wait() {
        // given: the access view has not published yet
        let node = setup_node(AccessView::pending()).await;
        let started = Instant::now();
        let reply = node.when_owner_asks(&secret(7)).await;
        // then: NotReady after a short wait, not after the answer timeout
        assert_refused(reply, RedeemCode::NotReady);
        assert!(
            started.elapsed() < Duration::from_secs(3),
            "waited {:?} for the view",
            started.elapsed()
        );
        node.then_invite_unspent().await;
    }

    #[tokio::test]
    async fn short_owner_frame_ends_the_handler() {
        // given: 100 of 129 bytes and the end of the stream
        let node = setup_node(admin_view()).await;
        let mut session = node.fx.when_client_connects().await;
        let frame = owner_frame(&secret(7), &issued(), pid(1));
        let reply = session.when_asks(&frame[..100]).await;
        // then: no reply, the handler finished, the invite is untouched
        assert!(
            reply.is_none(),
            "a reply came to a cut-off owner frame: {reply:?}"
        );
        session.then_handler_ends().await;
        node.then_invite_unspent().await;
    }

    #[tokio::test]
    async fn repeat_after_ok_gives_the_key_again() {
        // given: the invite is redeemed once
        let node = setup_node(admin_view()).await;
        assert_key(node.when_owner_asks(&secret(7)).await);
        // when: the same owner presents it again
        let again = node.when_owner_asks(&secret(7)).await;
        // then: the owner gets the key again
        assert_key(again);
    }

    #[tokio::test]
    async fn repeat_by_another_owner_is_used() {
        // given: the owner A redeemed the invite
        let node = setup_node(admin_view()).await;
        assert_key(node.when_owner_asks(&secret(7)).await);
        // when / then: the owner B brings the same secret
        assert_refused(node.when_owner_asks(&secret(8)).await, RedeemCode::Used);
    }

    #[tokio::test]
    async fn repeat_by_an_excluded_owner_is_used() {
        // given: the owner redeemed the invite, then the network excluded it
        let access = admin_view();
        let node = setup_node(access.clone()).await;
        assert_key(node.when_owner_asks(&secret(7)).await);
        access.publish(verdicts_of(&[server_id()], &[pid(7)]));
        // when / then
        assert_refused(node.when_owner_asks(&secret(7)).await, RedeemCode::Used);
    }

    #[tokio::test]
    async fn repeat_without_an_admit_record_is_used() {
        // given: the invite has the used mark, but no admit record exists
        let node = setup_node(admin_view()).await;
        node.when_marked_used().await;
        // when / then
        assert_refused(node.when_owner_asks(&secret(7)).await, RedeemCode::Used);
    }

    #[tokio::test]
    async fn repeat_with_an_admit_by_a_non_admin_is_used() {
        // given: the used mark, and an admit record of the owner written by a peer that is no admin
        let node = setup_node(admin_view()).await;
        node.when_marked_used().await;
        node.when_admit_key_holds(pid(30), pid(7), AclKind::Admit, pid(7));
        // when / then
        assert_refused(node.when_owner_asks(&secret(7)).await, RedeemCode::Used);
    }
    #[tokio::test]
    async fn repeat_with_an_admit_of_another_subject_is_used() {
        assert_used_with_admin_record(AclKind::Admit, pid(8)).await;
    }

    #[tokio::test]
    async fn repeat_with_a_record_of_another_kind_is_used() {
        assert_used_with_admin_record(AclKind::Block, pid(7)).await;
    }

    /// The used mark, and an admin record under the owner's admit key that is no admit of the owner: `Used`.
    async fn assert_used_with_admin_record(kind: AclKind, about: PeerId) {
        let node = setup_node(admin_view()).await;
        node.when_marked_used().await;
        node.when_admit_key_holds(server_id(), pid(7), kind, about);
        assert_refused(node.when_owner_asks(&secret(7)).await, RedeemCode::Used);
    }
}

/// The invite secret that `setup_node` issued (the one `old_frame` carries).
fn issued() -> InviteSecret {
    InviteSecret::from_bytes([7; 32])
}

/// The id of the server's node: the inbox transport `secret(2)` is also the author of its replica.
fn server_id() -> PeerId {
    pid(2)
}

/// A ledger where `admitted` are admitted and `excluded` are excluded by votes.
fn ledger_of(admitted: &[PeerId], excluded: &[PeerId]) -> Votes {
    let by_votes = || Exclusion::removed(server_id(), 10);
    Votes {
        admitted: admitted.iter().copied().collect(),
        excluded: excluded.iter().map(|p| (*p, by_votes())).collect(),
        admissions: Default::default(),
        admins: BTreeSet::from([server_id()]),
        closed: None,
        invited_as: Default::default(),
        standing: Default::default(),
    }
}

/// A view that has published the server's verdicts (the server is the admin) over the given facts.
fn view(admitted: &[PeerId], excluded: &[PeerId], blocks: &[PeerId]) -> AccessView {
    let verdicts = Verdicts {
        blocks: blocks.iter().copied().collect::<BTreeSet<_>>(),
        ..verdicts_of(admitted, excluded)
    };
    let access = AccessView::open();
    access.publish(verdicts);
    access
}

/// The server's verdicts over the given facts, with no local blocks.
fn verdicts_of(admitted: &[PeerId], excluded: &[PeerId]) -> Verdicts {
    Verdicts {
        me: server_id(),
        ledger: Arc::new(ledger_of(admitted, excluded)),
        blocks: BTreeSet::new(),
    }
}

/// The view of a network where the server is the only admin and member.
fn admin_view() -> AccessView {
    view(&[server_id()], &[], &[])
}

fn assert_key(reply: Option<RedeemReply>) {
    match reply {
        Some(RedeemReply::Key(key)) => {
            assert_eq!(key.to_bytes(), KEY, "the key of another network")
        }
        other => panic!("expected the network key, got {other:?}"),
    }
}

/// The server node over a filled list with one issued invite.
struct Node {
    fx: Fixture,
    shared: Arc<dyn Replica>,
    mem: Arc<MemReplica>,
    list: DomainList,
    _keep: (Arc<MemSyncNet>, Arc<MemSync>),
}

async fn setup_node(access: AccessView) -> Node {
    let net = MemSyncNet::new();
    let ctx = SyncCtx {
        secret: secret(2),
        network_seed: [9; 32],
        store_dir: None,
    };
    let backend = net.backend(ctx);
    let mem = backend.replica_mem(REPLICA_NET).unwrap();
    let shared: Arc<dyn Replica> = mem.clone();
    let own: Arc<dyn Replica> = backend.replica_mem(REPLICA_DOMAINS).unwrap();
    let list = DomainList::open(shared.clone(), own).await.unwrap();
    let record = issue_record(crate::transport::net_mainline::unix_now(), Some("Masha"));
    Ledger::of(&list)
        .issue_as(&issued().hash_hex(), &record, Some(pid(2)))
        .await
        .unwrap();
    let fx = setup(Opts {
        access,
        list: Some(list.clone()),
        ..Opts::default()
    });
    Node {
        fx,
        shared,
        mem,
        list,
        _keep: (net, backend),
    }
}

impl Node {
    /// A new connection from the client transport `pid(1)` carrying the owner frame of `owner`.
    async fn when_owner_asks(&self, owner: &NodeSecret) -> Option<RedeemReply> {
        let session = self.fx.when_client_connects().await;
        session
            .when_asks(&owner_frame(owner, &issued(), pid(1)))
            .await
    }

    /// The used mark of the invite, written without any admit record.
    async fn when_marked_used(&self) {
        let now = crate::transport::net_mainline::unix_now();
        let hash = issued().hash_hex();
        Ledger::of(&self.list).mark_used(&hash, now).await.unwrap();
    }

    /// The admit key of `key_of` holds a record of `kind` about `about`, as arrived from `author`.
    fn when_admit_key_holds(&self, author: PeerId, key_of: PeerId, kind: AclKind, about: PeerId) {
        let value = AclValue {
            kind,
            subject: about,
            via: Via::Invite,
            made_unix: 1,
            note: String::new(),
        };
        self.mem.put_raw(ReplicaEntry {
            author,
            key: admit_key(&key_of),
            value: bytes::Bytes::from(encode(&value)),
            ts_micros: 1_000_000,
        });
    }

    /// Live entries under the prefix in the shared replica.
    async fn count(&self, prefix: &str) -> usize {
        live(self.shared.scan(prefix.as_bytes()).await.unwrap()).len()
    }

    /// The server's own parsed admit record of `subject`.
    async fn admit_of(&self, subject: PeerId) -> Option<AclValue> {
        let entry = self
            .shared
            .get(server_id(), &admit_key(&subject))
            .await
            .unwrap()?;
        match parse_entry(&entry) {
            Parsed::Record { value, .. } => Some(value),
            other => panic!("not a record under the admit key: {other:?}"),
        }
    }

    /// No claim, no used mark, no admit, and the storage still grants the invite.
    async fn then_invite_unspent(&self) {
        for prefix in ["invite-claim/", "invite-used/", "acl/admit/"] {
            assert_eq!(
                self.count(prefix).await,
                0,
                "something was written under {prefix}"
            );
        }
        let verdict = Ledger::of(&self.list)
            .verdict(
                &issued().hash_hex(),
                crate::transport::net_mainline::unix_now(),
                None,
            )
            .await;
        assert_eq!(verdict, IssueVerdict::Grant, "the invite is spent");
    }
}

#[path = "server_owner_repeat_tests.rs"]
mod repeat_tests;
