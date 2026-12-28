//! Tests of the exit choice by country when the network document can't be read.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;

use crate::members::membership::Members;
use crate::proxy::domains::DomainList;
use crate::proxy::route::{Route, RouteCtx};
use crate::proxy::route_country::ExitChoice;
use crate::site_checks::geoip::Country;
use crate::transport::net::facade::test_support::{pid, secret, within};
use crate::transport::net::mem::MemSyncNet;
use crate::transport::net::stream::BoxFuture;
use crate::transport::net::{
    NetError, NetResult, PeerId, Replica, ReplicaEntry, ReplicaEvent, ReplicaId, SyncBackend,
    SyncCtx, REPLICA_DOMAINS, REPLICA_NET,
};

/// A replica over a memory one whose `scan` fails while the flag is on.
struct FlakyScan {
    inner: Arc<dyn Replica>,
    failing: AtomicBool,
}

impl Replica for FlakyScan {
    fn id(&self) -> ReplicaId {
        self.inner.id()
    }

    fn me(&self) -> PeerId {
        self.inner.me()
    }

    fn set_own(&self, key: &[u8], value: Bytes) -> BoxFuture<'_, NetResult<()>> {
        self.inner.set_own(key, value)
    }

    fn del_own(&self, key: &[u8]) -> BoxFuture<'_, NetResult<()>> {
        self.inner.del_own(key)
    }

    fn get(&self, author: PeerId, key: &[u8]) -> BoxFuture<'_, NetResult<Option<ReplicaEntry>>> {
        self.inner.get(author, key)
    }

    fn scan(&self, prefix: &[u8]) -> BoxFuture<'_, NetResult<Vec<ReplicaEntry>>> {
        match self.failing.load(Ordering::SeqCst) {
            true => Box::pin(async { Err(NetError::Config("scan failed".into())) }),
            false => self.inner.scan(prefix),
        }
    }

    fn latest_per_key(&self, prefix: &[u8]) -> BoxFuture<'_, NetResult<Vec<ReplicaEntry>>> {
        self.inner.latest_per_key(prefix)
    }

    fn subscribe(&self) -> tokio::sync::broadcast::Receiver<ReplicaEvent> {
        self.inner.subscribe()
    }

    fn start_sync(&self) -> BoxFuture<'_, NetResult<()>> {
        self.inner.start_sync()
    }

    fn sync_with(&self, peer: PeerId) -> BoxFuture<'_, NetResult<()>> {
        self.inner.sync_with(peer)
    }
}

/// A route whose document can't be read.
async fn broken_route() -> (RouteCtx, impl std::any::Any) {
    let sync = MemSyncNet::new();
    let backend = sync.backend(SyncCtx {
        secret: secret(1),
        network_seed: [9; 32],
        store_dir: None,
    });
    let inner = backend.open_replica(REPLICA_NET).await.unwrap();
    let own = backend.open_replica(REPLICA_DOMAINS).await.unwrap();
    let shared = Arc::new(FlakyScan {
        inner,
        failing: AtomicBool::new(false),
    });
    let list = DomainList::open(shared.clone(), own).await.unwrap();
    shared.failing.store(true, Ordering::SeqCst);
    let route = RouteCtx::new(Members::default(), list, pid(1), vec![]);
    (route, (sync, backend))
}

fn country(code: &str) -> ExitChoice {
    ExitChoice {
        exits: Vec::new(),
        country: Country::parse(code),
    }
}

#[tokio::test]
async fn a_failed_first_read_keeps_the_connection_until_the_country_changes() {
    let (route, _keep) = broken_route().await;
    route.set_choice(country("RU"));
    let waiting = route.clone();
    let mut wait =
        crate::node::output::spawn(async move { waiting.wait_until_exit_dropped(pid(2)).await });
    let early = tokio::time::timeout(Duration::from_millis(200), &mut wait).await;
    assert!(early.is_err(), "the new connection stays");

    route.set_choice(country("DE"));

    within("the wait ends", wait).await.unwrap();
}

#[tokio::test]
async fn an_empty_choice_reads_no_document() {
    let (route, _keep) = broken_route().await;

    assert_eq!(route.choose_now().await.unwrap(), Route::Direct);
}
