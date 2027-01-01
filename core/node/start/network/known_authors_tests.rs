//! Tests for the member list as the source of the known authors.

use super::*;
use crate::members::access::freeze::Freeze;
use crate::members::access::tally::{Exclusion, Ledger};
use crate::members::network_key::NetworkKey;
use crate::node::config::NodeConfig;
use crate::node::start::boot::boot_endpoint;
use crate::node::start::network::spawn_with;
use crate::transport::net::contract::pid;
use crate::transport::net::mem::{sync_ctor as mem_ctor, MemSyncNet};
use crate::transport::net::stream::BoxFuture;
use crate::transport::net::sync_backend::{Swarm, SyncBackend, SyncCtx};
use crate::transport::net::{NetResult, Registry, Replica};
use std::sync::Mutex;

const ME: u8 = 1;
const ROOT: u8 = 2;

fn ledger_of(members: &[u8]) -> Ledger {
    let mut ledger = Ledger::empty();
    ledger.admitted.extend(members.iter().map(|n| pid(*n)));
    ledger
}

fn verdicts(ledger: Ledger) -> Verdicts {
    Verdicts {
        me: pid(ME),
        ledger: Arc::new(ledger),
        blocks: BTreeSet::new(),
    }
}

fn authors(ids: &[u8], learning: bool) -> Authors {
    Authors {
        ids: ids.iter().map(|n| *pid(*n).as_bytes()).collect(),
        learning,
    }
}

#[test]
fn only_the_creator_is_known_before_the_first_verdicts() {
    let view = AccessView::pending();
    assert_eq!(*known_authors(view, pid(ROOT))(), authors(&[ROOT], true));
}

#[test]
fn a_node_that_is_not_a_member_knows_the_list_and_still_learns() {
    let view = AccessView::pending();
    let source = known_authors(view.clone(), pid(ROOT));
    view.publish(verdicts(ledger_of(&[3])));
    assert_eq!(*source(), authors(&[ROOT, 3], true));
}

#[test]
fn members_removed_nodes_admins_and_the_creator_are_known() {
    let view = AccessView::pending();
    let source = known_authors(view.clone(), pid(ROOT));
    let mut ledger = ledger_of(&[ME, 3, 7]);
    for n in [7, 8] {
        let removed = Exclusion::removed(pid(ROOT), 1);
        ledger.excluded.insert(pid(n), removed);
    }
    ledger.admins.insert(pid(9));
    view.publish(verdicts(ledger));
    assert_eq!(*source(), authors(&[ME, ROOT, 3, 7, 8, 9], false));
}

#[test]
fn hidden_and_frozen_former_admins_are_known() {
    let mut ledger = ledger_of(&[ME]);
    ledger.standing.hidden.insert(pid(4));
    ledger.standing.frozen.insert(
        pid(5),
        Freeze {
            author: pid(ROOT),
            subject: pid(5),
            by: pid(ROOT),
            at_micros: 1,
            items: Vec::new(),
        },
    );
    ledger.standing.lost.insert(pid(6), (pid(ROOT), 1));
    let got = authors_of(Some(&verdicts(ledger)), pid(ROOT));
    assert_eq!(got, authors(&[ME, ROOT, 4, 5, 6], false));
}

/// A `mem` sync that keeps the source that the node gives it.
struct Spy {
    inner: Arc<dyn SyncBackend>,
    source: Arc<Mutex<Option<KnownAuthors>>>,
}

impl SyncBackend for Spy {
    fn name(&self) -> &'static str {
        "spy"
    }

    fn join_swarm(&self, topic: [u8; 32], bootstrap: &[PeerId]) -> BoxFuture<'_, NetResult<Swarm>> {
        self.inner.join_swarm(topic, bootstrap)
    }

    fn open_replica(&self, name: &str) -> BoxFuture<'_, NetResult<Arc<dyn Replica>>> {
        self.inner.open_replica(name)
    }

    fn attach_known_authors(&self, known: KnownAuthors) {
        *self.source.lock().unwrap() = Some(known);
    }
}

fn spy_registry(source: Arc<Mutex<Option<KnownAuthors>>>) -> Registry {
    let mem = mem_ctor(MemSyncNet::new());
    let mut registry = Registry::new();
    registry.add_sync(
        "spy",
        Box::new(move |ctx: SyncCtx| {
            let (inner, source) = (mem(ctx), source.clone());
            Box::pin(async move {
                let inner = inner.await?;
                Ok(Arc::new(Spy { inner, source }) as Arc<dyn SyncBackend>)
            })
        }),
    );
    registry
}

#[tokio::test]
async fn spawn_network_gives_the_replica_its_known_authors() {
    let mut cfg = NodeConfig::for_loopback_test(NetworkKey::generate().unwrap());
    cfg.settings.net_choice.sync = "spy".into();
    let boot = boot_endpoint(&cfg).await.unwrap();
    let kept = Arc::new(Mutex::new(None));
    let (net, _inbound) = spawn_with(&cfg, &boot, spy_registry(kept.clone()))
        .await
        .unwrap();
    let source = kept.lock().unwrap().clone().expect("the source was given");
    assert!(source().ids.contains(cfg.net_root.as_bytes()));
    // The source reads the list of the node.
    let mut ledger = ledger_of(&[ME, 3]);
    ledger.admins.insert(cfg.net_root);
    net.members.access().publish(verdicts(ledger));
    assert!(source().ids.contains(pid(3).as_bytes()));
    boot.background_abort_handles.iter().for_each(|t| t.abort());
    net.stack.close().await;
}
