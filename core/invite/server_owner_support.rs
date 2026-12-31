//! Fixtures of the invite server's owner-path tests: a real `InviteServer` over a filled in-memory domain
//! list holding the issue record of the invite "Masha"; its access view is built by the real tally from a small
//! network (the server is `me` and the root). The owner frame is handed to `owner_reply` directly, without a
//! transport.

use std::sync::{Arc, OnceLock};

use bytes::Bytes;

use super::*;
use crate::invite::proof::sign_owner;
use crate::invite::store::{issue_key, issue_record, ClaimRecord, IssueVerdict};
use crate::invite::store_admins::issue_value;
use crate::invite::wire::{
    encode_owner_request, parse_invite_reply, RedeemReply, OWNER_REQUEST_LEN,
};
use crate::invite::InviteSecret;
use crate::members::access::authority::{Power, PowerIn};
use crate::members::access::record::Via;
use crate::members::access::tally::{Ledger as Votes, TallyInput};
use crate::members::access::view::{AccessView, Verdicts};
use crate::transport::net::facade::test_support::{pid, secret};
use crate::transport::net::mem::{MemReplica, MemSync, MemSyncNet};
use crate::transport::net::sync_backend::{SyncCtx, REPLICA_DOMAINS, REPLICA_NET};
use crate::transport::net::{live, NodeSecret, Replica, ReplicaEntry};

/// The network key with which `setup_node` builds the server.
pub(super) const KEY: [u8; 32] = [1; 32];

/// The server's own id: the replica author, the inbox transport `secret(2)`.
pub(super) fn me() -> PeerId {
    pid(2)
}

pub(super) fn owner_id() -> PeerId {
    pid(7)
}

/// A peer that is no admin of the test network and sorts before the server (a claim of it makes the server yield).
pub(super) fn stranger_before_me() -> PeerId {
    (10..=250u8)
        .map(pid)
        .find(|p| p.as_bytes() < me().as_bytes())
        .expect("no peer id sorts before the server")
}

pub(super) fn issued() -> InviteSecret {
    InviteSecret::from_bytes([7; 32])
}

pub(super) fn now() -> u64 {
    crate::transport::net_mainline::unix_now()
}

/// The tally input of a network where the server, its root, admitted every member of `members`.
pub(super) fn input_of(members: &[PeerId]) -> TallyInput {
    let admit = |subject: &PeerId| PowerIn {
        author: me(),
        power: Power::Admit(Via::Invite),
        subject: *subject,
        ts_micros: 1_000_000,
    };
    TallyInput {
        me: me(),
        root: me(),
        votes: Vec::new(),
        powers: members.iter().filter(|m| **m != me()).map(admit).collect(),
        notes: std::collections::BTreeMap::new(),
        freezes: Vec::new(),
    }
}

pub(super) fn access_with(ledger: Votes) -> AccessView {
    let access = AccessView::open();
    access.publish(Verdicts {
        me: me(),
        ledger: Arc::new(ledger),
        blocks: Default::default(),
    });
    access
}

pub(super) fn owner_frame(owner: &NodeSecret) -> [u8; OWNER_REQUEST_LEN] {
    let sig = sign_owner(owner, &issued(), pid(1));
    encode_owner_request(&issued(), owner.peer_id(), &sig)
}

pub(super) fn assert_refused(reply: Option<RedeemReply>, want: RedeemCode) {
    match reply {
        Some(RedeemReply::Refused(got)) => {
            assert_eq!(got, want, "the refusal code is not the expected one")
        }
        other => panic!("expected the refusal {want:?}, got {other:?}"),
    }
}

/// The server over a filled list with one issued invite.
pub(super) struct Node {
    pub(super) server: InviteServer,
    pub(super) shared: Arc<dyn Replica>,
    pub(super) mem: Arc<MemReplica>,
    pub(super) list: DomainList,
    _keep: (Arc<MemSyncNet>, Arc<MemSync>),
}

pub(super) async fn setup_node(access: AccessView) -> Node {
    let node = setup_managed_node(access).await;
    let record = issue_record(now(), Some("Masha"));
    Ledger::of(&node.list)
        .issue_as(&issued().hash_hex(), &record, None)
        .await
        .unwrap();
    node
}

/// The server over a filled list with no issue record yet; tests add the records they need.
pub(super) async fn setup_managed_node(access: AccessView) -> Node {
    setup_rooted_node(access, me()).await
}

/// `setup_managed_node` in a network that `root` created.
pub(super) async fn setup_rooted_node(access: AccessView, root: PeerId) -> Node {
    setup_wrapped_node(access, root, |shared| shared).await
}

/// `setup_rooted_node` whose server reads the shared replica through `wrap`.
pub(super) async fn setup_wrapped_node(
    access: AccessView,
    root: PeerId,
    wrap: impl FnOnce(Arc<dyn Replica>) -> Arc<dyn Replica>,
) -> Node {
    let net = MemSyncNet::new();
    let ctx = SyncCtx {
        secret: secret(2),
        network_seed: [9; 32],
        store_dir: None,
    };
    let backend = net.backend(ctx);
    let mem = backend.replica_mem(REPLICA_NET).unwrap();
    let shared: Arc<dyn Replica> = wrap(mem.clone());
    let own: Arc<dyn Replica> = backend.replica_mem(REPLICA_DOMAINS).unwrap();
    let list = DomainList::open(shared.clone(), own).await.unwrap();
    let cell = Arc::new(OnceLock::new());
    drop(cell.set(list.clone()));
    let key = NetworkKey::from_bytes(KEY);
    let server = InviteServer::new(key.clone(), cell, access, key, root);
    Node {
        server,
        shared,
        mem,
        list,
        _keep: (net, backend),
    }
}

impl Node {
    /// The owner presents the invite over a connection whose transport id is `pid(1)`.
    pub(super) async fn when_owner_asks(&self, owner: &NodeSecret) -> Option<RedeemReply> {
        let reply = self
            .server
            .owner_reply(&owner_frame(owner), pid(1), "test")
            .await;
        parse_invite_reply(&reply)
    }

    /// The last phase of the owner path, called without the earlier checks.
    pub(super) async fn when_settled_directly(&self) -> (RedeemCode, Option<NetworkKey>) {
        let ledger = Ledger::of(&self.list);
        let hash = issued().hash_hex();
        self.server
            .settle_and_grant(&self.list, &ledger, &hash, owner_id())
            .await
    }

    /// The first phase alone: the verdict and the claim.
    pub(super) async fn when_claim_placed_directly(&self) -> Result<(), RedeemCode> {
        let ledger = Ledger::of(&self.list);
        self.server.place_claim(&ledger, &issued().hash_hex()).await
    }

    /// An issue record of the invite as arrived from `author`, who names itself as the issuer.
    pub(super) fn when_issued_by(&self, author: PeerId, made_unix: u64, who: &str) {
        let rec = issue_record(made_unix, Some(who));
        let value = issue_value(&rec, Some(author)).unwrap();
        self.mem.put_raw(ReplicaEntry {
            author,
            key: issue_key(&issued().hash_hex()),
            value: Bytes::from(value),
            ts_micros: made_unix * 1_000_000,
        });
    }

    /// A live claim on the invite as arrived from `author`.
    pub(super) fn when_claimed_by(&self, author: PeerId) {
        let value = postcard::to_stdvec(&ClaimRecord {
            v: 1,
            claimed_unix: now(),
        })
        .unwrap();
        self.mem.put_raw(ReplicaEntry {
            author,
            key: format!("invite-claim/{}", issued().hash_hex()).into_bytes(),
            value: Bytes::from(value),
            ts_micros: now() * 1_000_000,
        });
    }

    /// Live entries under the prefix in the shared replica.
    pub(super) async fn count(&self, prefix: &str) -> usize {
        live(self.shared.scan(prefix.as_bytes()).await.unwrap()).len()
    }

    /// No claim, no used mark, no admit, and the storage still grants the invite.
    pub(super) async fn then_invite_unspent(&self) {
        for prefix in ["invite-claim/", "invite-used/", "acl/admit/"] {
            assert_eq!(
                self.count(prefix).await,
                0,
                "something was written under {prefix}"
            );
        }
        let verdict = Ledger::of(&self.list)
            .verdict(&issued().hash_hex(), now(), None)
            .await;
        assert_eq!(verdict, IssueVerdict::Grant, "the invite is spent");
    }
}
