//! Helpers for end-to-end tests of the one-time invite (`core/tests/invite_once_loopback.rs`): loopback
//! nodes, issuing a record, joining by a client with short pauses, polling waits with a ceiling.
//! Included via `#[path]`, like the rest of `core/tests/common/*`.
#![allow(dead_code)] // each test crate takes its own subset

use std::time::Duration;

use meshtown_core::invite::redeem::{redeem, Progress, RedeemError, RedeemOpts};
use meshtown_core::invite::store::{issue_record, IssueVerdict, Ledger};
use meshtown_core::invite::{InviteHead, InviteSecret};
use meshtown_core::members::access::actions::{apply, MemberAction};
use meshtown_core::members::access::record::{ensure, AclKind, AclValue, Via};
use meshtown_core::members::network_key::{managed_key, NetworkKey};
use meshtown_core::node::{self, NodeConfig, RunningNode};
use meshtown_core::transport::net::mem::process_net;
use meshtown_core::transport::net::{NodeSecret, PeerAddr, PeerId};
use meshtown_core::transport::net_mainline::unix_now;
use tokio::time::{sleep, timeout, Instant};

// A crate that includes several of these helper files compiles `wait.rs` once per file.
#[allow(clippy::duplicate_mod)]
#[path = "wait.rs"]
mod wait;
#[allow(unused_imports)]
pub(crate) use wait::{eventually_within, introduce, wait_member, wait_until};

/// How many seconds the client tries to join in a test where joining must succeed.
pub(crate) const ENTRY_LIMIT_SECS: u64 = 20;
pub(crate) const HOUR: u64 = 3600;
/// The seed of the joining node's permanent key in `redeem_via`.
pub(crate) const OWNER_SEED: u8 = 5;
/// The seed of another joining node: a second newcomer that is not the first one.
pub(crate) const OTHER_OWNER_SEED: u8 = 6;
/// The seed of the creator's permanent key: the loopback root.
const ROOT_SEED: u8 = 31;

/// Node A of the network and everything the tests need about it.
pub(crate) struct Rig {
    pub(crate) key: NetworkKey,
    pub(crate) a: RunningNode,
    pub(crate) addr: PeerAddr,
}

pub(crate) async fn setup() -> Rig {
    let key = NetworkKey::generate().unwrap();
    let a = start(&key).await;
    let addr = addr_of(&a);
    Rig { key, a, addr }
}

/// `setup` plus a control: the node admits by the right address. Without it a refusal under someone else's id would prove
/// nothing: a server that doesn't accept ALPN would refuse the same way.
pub(crate) async fn setup_serving() -> Rig {
    let rig = setup().await;
    let control = rig.issue(unix_now()).await;
    rig.redeem(&control)
        .await
        .expect("control: the server must admit by the right address");
    rig
}

impl Rig {
    /// A new network head of the node; the issue record is written with time `made_unix` (the head is "now").
    pub(crate) async fn issue(&self, made_unix: u64) -> InviteHead {
        let head = fresh_head(&self.key, unix_now());
        record_issue(&self.a, &head, made_unix).await;
        head
    }

    pub(crate) async fn redeem(&self, head: &InviteHead) -> Result<NetworkKey, RedeemError> {
        self.redeem_as(head, OWNER_SEED).await
    }

    /// The join of the node whose permanent key has the given seed.
    pub(crate) async fn redeem_as(
        &self,
        head: &InviteHead,
        seed: u8,
    ) -> Result<NetworkKey, RedeemError> {
        let opts = quick_opts(head, ENTRY_LIMIT_SECS);
        redeem_as(head, std::slice::from_ref(&self.addr), opts, seed).await
    }

    pub(crate) fn ledger(&self) -> Ledger {
        Ledger::of(&self.a.domains)
    }

    pub(crate) async fn verdict(&self, head: &InviteHead) -> IssueVerdict {
        self.ledger()
            .verdict(&head.secret.hash_hex(), unix_now(), None)
            .await
    }
}

/// The config of a Managed network node whose base is `base` and whose creator is the loopback root: the
/// list is consulted, the permanent key is that of `seed`.
pub(crate) fn member_config(base: &NetworkKey, seed: u8) -> NodeConfig {
    let key = managed_key(&base.to_bytes(), &loopback_root());
    let mut cfg = NodeConfig::for_loopback_test(key);
    cfg.open_list = false;
    cfg.net_root = loopback_root();
    cfg.reply_secret = base.clone();
    cfg.identity_secret = Some(NodeSecret::from_bytes(&[seed; 32]));
    cfg
}

/// The creator of the Managed network whose base is `base`; returns once it may issue invites.
pub(crate) async fn start(base: &NetworkKey) -> RunningNode {
    let node = node::start_node(member_config(base, ROOT_SEED))
        .await
        .unwrap();
    let ready = || meshtown_core::invite::make(&source_of(&node), None).is_ok();
    assert!(
        wait_until(Duration::from_secs(10), ready).await,
        "the creator did not become able to invite within 10 s"
    );
    node
}

/// A second admin next to `root`: the creator admits the member of `seed`, introduces itself and makes it an admin.
pub(crate) async fn start_second_admin(
    root: &RunningNode,
    base: &NetworkKey,
    seed: u8,
) -> RunningNode {
    let id = NodeSecret::from_bytes(&[seed; 32]).peer_id();
    let value = AclValue {
        kind: AclKind::Admit,
        subject: id,
        via: Via::None,
        made_unix: unix_now(),
        note: String::new(),
    };
    ensure(root.domains.shared_replica().as_ref(), &value)
        .await
        .unwrap();
    root.access.refresh().await.unwrap();
    let b = node::start_node(member_config(base, seed)).await.unwrap();
    root.introduce(addr_of(&b)).await;
    wait_members(root, &b).await;
    let granted = apply(&root.access, MemberAction::Grant(b.id)).await;
    assert_eq!(
        granted,
        Ok(true),
        "the creator must make the member an admin"
    );
    let ready = || meshtown_core::invite::make(&source_of(&b), None).is_ok();
    assert!(
        wait_until(Duration::from_secs(10), ready).await,
        "the second admin did not become able to invite within 10 s"
    );
    b
}

/// What `RunningNode::invite_source` (it is `pub(crate)`) assembles from the node's public fields.
fn source_of(node: &RunningNode) -> meshtown_core::invite::Source {
    meshtown_core::invite::Source {
        stack: node.stack.clone(),
        members: node.members.clone(),
        key: node.network_key.clone(),
        root: node.net_root,
        reply_secret: node.reply_secret.clone(),
        label: node.network_label.clone(),
        domains: node.domains.clone(),
    }
}

/// The creator of every loopback test network: the fixed root of `NodeConfig::for_loopback_test`.
pub(crate) fn loopback_root() -> PeerId {
    NodeSecret::from_bytes(&[31; 32]).peer_id()
}

/// A head of the network whose base is `key` and whose creator is the loopback root.
pub(crate) fn fresh_head(key: &NetworkKey, made_unix: u64) -> InviteHead {
    let root = loopback_root();
    InviteHead {
        secret: InviteSecret::generate().unwrap(),
        network_id: managed_key(&key.to_bytes(), &root).subkeys().network_id,
        label: None,
        made_unix,
        root,
    }
}

pub(crate) async fn record_issue(node: &RunningNode, head: &InviteHead, made_unix: u64) {
    let ledger = Ledger::of(&node.domains);
    ledger
        .issue_as(
            &head.secret.hash_hex(),
            &issue_record(made_unix, None),
            Some(node.id),
        )
        .await
        .unwrap();
}

/// A node's address in the `mem` network: its key is given by `KeyedMem`; `id` is any (someone else's id under a peer's address
/// won't be found, but a node with such an id exists in the network — for the check "not the one that was called").
pub(crate) fn loopback_addr(id: PeerId, _node: &RunningNode) -> PeerAddr {
    PeerAddr::new(id)
}

pub(crate) fn addr_of(node: &RunningNode) -> PeerAddr {
    PeerAddr::new(node.id)
}

pub(crate) fn stranger_id() -> PeerId {
    NodeSecret::from_bytes(&[42; 32]).peer_id()
}

/// Pauses of 100–400 ms instead of 5–60 s, the limit is `limit_secs` from now: broken code doesn't hang for a day.
pub(crate) fn quick_opts(head: &InviteHead, limit_secs: u64) -> RedeemOpts {
    RedeemOpts {
        first_pause: Duration::from_millis(100),
        max_pause: Duration::from_millis(400),
        deadline_unix: unix_now() + limit_secs,
        ..RedeemOpts::for_head(head)
    }
}

/// The same with a 100 ms pause on all rounds: in a short time several attempts fit.
pub(crate) fn short_opts(head: &InviteHead, limit_secs: u64) -> RedeemOpts {
    RedeemOpts {
        max_pause: Duration::from_millis(100),
        ..quick_opts(head, limit_secs)
    }
}

fn ignore(_: Progress) {}

/// `redeem` with a ceiling in case of a hang: the client's limit must return an answer earlier.
/// The transport is a temporary node in the process-wide `mem` network.
pub(crate) async fn redeem_via(
    head: &InviteHead,
    peers: &[PeerAddr],
    opts: RedeemOpts,
) -> Result<NetworkKey, RedeemError> {
    redeem_as(head, peers, opts, OWNER_SEED).await
}

/// `redeem_via` for the node whose permanent key has the given seed.
pub(crate) async fn redeem_as(
    head: &InviteHead,
    peers: &[PeerAddr],
    opts: RedeemOpts,
    seed: u8,
) -> Result<NetworkKey, RedeemError> {
    let transport = node::bind_ephemeral(Some(&process_net())).await.unwrap();
    let owner = NodeSecret::from_bytes(&[seed; 32]);
    let call = redeem(head, peers, &opts, &ignore, transport, &owner);
    timeout(Duration::from_secs(60), call)
        .await
        .expect("redeem did not return within 60 s")
}

/// Waits until the nodes become members of each other (otherwise the shared document reconciliation won't start).
pub(crate) async fn wait_members(a: &RunningNode, b: &RunningNode) {
    let both = || a.members.is_member(b.id) && b.members.is_member(a.id);
    assert!(
        wait_until(Duration::from_secs(10), both).await,
        "the nodes did not become members within 10 s"
    );
}

/// Polls the node's verdict on the head's secret until it becomes `want` or the limit expires.
pub(crate) async fn wait_verdict(
    node: &RunningNode,
    head: &InviteHead,
    want: IssueVerdict,
    secs: u64,
) -> bool {
    let ledger = Ledger::of(&node.domains);
    let hash = head.secret.hash_hex();
    let deadline = Instant::now() + Duration::from_secs(secs);
    loop {
        if ledger.verdict(&hash, unix_now(), None).await == want {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        sleep(Duration::from_millis(50)).await;
    }
}
