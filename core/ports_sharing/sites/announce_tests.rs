//! Tests of the site announcer over an in-memory replica.

use std::sync::Arc;

use bytes::Bytes;

use crate::ports_sharing::types::Audience;
use crate::transport::net::mem::{MemReplica, MemSyncNet};
use crate::transport::net::sync_backend::{SyncCtx, REPLICA_NET};
use crate::transport::net::{
    BoxFuture, NetError, NetResult, NodeSecret, PeerId, Replica, ReplicaEntry, ReplicaEvent,
    ReplicaId,
};

use super::super::record::{decode_site_record, site_key};
use super::*;

fn site(name: &str, ports: &[u16]) -> Site {
    Site {
        name: name.into(),
        ports: ports.to_vec(),
        audience: Audience::All,
    }
}

fn peer(seed: u8) -> PeerId {
    NodeSecret::from_bytes(&[seed; 32]).peer_id()
}

struct Rig {
    doc: SitesDoc,
    rep: Arc<MemReplica>,
    table: SitesTable,
    announced: Announced,
    cleaned: bool,
}

fn rig(sites: Vec<Site>) -> Rig {
    let ctx = SyncCtx {
        secret: NodeSecret::from_bytes(&[3; 32]),
        network_seed: [9; 32],
        store_dir: None,
    };
    let rep = MemSyncNet::new()
        .backend(ctx)
        .replica_mem(REPLICA_NET)
        .unwrap();
    Rig {
        doc: SitesDoc::new(rep.clone()),
        rep,
        table: SitesTable::new(sites),
        announced: Announced::new(),
        cleaned: false,
    }
}

impl Rig {
    async fn run(&mut self) -> Result<()> {
        cycle(
            &self.doc,
            &self.table,
            &mut self.announced,
            &mut self.cleaned,
        )
        .await
    }

    async fn own_names(&self) -> Vec<String> {
        self.doc.own_names().await.unwrap()
    }
}

#[tokio::test]
async fn table_reaches_the_document() {
    let mut r = rig(vec![site("stand", &[80, 443])]);
    r.run().await.unwrap();
    let views = r.doc.read_all().await.unwrap();
    assert_eq!(views.len(), 1);
    assert_eq!(views[0].name, "stand");
    assert_eq!(views[0].record.as_ref().unwrap().ports, [80, 443]);
}

#[tokio::test]
async fn changed_site_is_written_again_and_equal_one_is_not() {
    let mut r = rig(vec![site("stand", &[80])]);
    r.run().await.unwrap();
    let stamp = |r: &Rig| {
        let entries = r.rep.clone();
        async move { entries.scan(b"site/").await.unwrap()[0].ts_micros }
    };
    let first = stamp(&r).await;
    r.run().await.unwrap();
    assert_eq!(stamp(&r).await, first);
    r.table.set_sites(vec![site("stand", &[80, 81])]);
    r.run().await.unwrap();
    let views = r.doc.read_all().await.unwrap();
    assert_eq!(views[0].record.as_ref().unwrap().ports, [80, 81]);
}

#[tokio::test]
async fn removed_site_record_is_deleted() {
    let mut r = rig(vec![site("a", &[80]), site("b", &[80])]);
    r.run().await.unwrap();
    r.table.set_sites(vec![site("b", &[80])]);
    r.run().await.unwrap();
    assert_eq!(r.own_names().await, ["b"]);
    r.table.set_sites(vec![]);
    r.run().await.unwrap();
    assert!(r.own_names().await.is_empty());
    assert!(r.doc.read_all().await.unwrap().is_empty());
}

#[tokio::test]
async fn delete_of_one_site_keeps_the_longer_name() {
    let mut r = rig(vec![site("a", &[80]), site("a.b", &[80])]);
    r.run().await.unwrap();
    r.table.set_sites(vec![site("a.b", &[80])]);
    r.run().await.unwrap();
    assert_eq!(r.own_names().await, ["a.b"]);
}

#[tokio::test]
async fn stale_own_entries_are_removed_at_the_first_cycle() {
    let mut r = rig(vec![site("keep", &[80])]);
    r.doc.publish(&site("old", &[80])).await.unwrap();
    r.run().await.unwrap();
    assert_eq!(r.own_names().await, ["keep"]);
}

#[tokio::test]
async fn foreign_site_records_are_never_removed() {
    let mut r = rig(vec![site("mine", &[80])]);
    let value = crate::ports_sharing::sites::record::encode_site_record(
        &crate::ports_sharing::sites::SiteRecord::from(&site("theirs", &[80])),
    );
    r.rep.put_raw(ReplicaEntry {
        author: peer(7),
        key: site_key("theirs"),
        value: Bytes::from(value),
        ts_micros: 1_000_000,
    });
    r.run().await.unwrap();
    r.table.set_sites(vec![]);
    r.run().await.unwrap();
    let views = r.doc.read_all().await.unwrap();
    assert_eq!(views.len(), 1);
    assert_eq!(
        (views[0].author, views[0].name.as_str()),
        (peer(7), "theirs")
    );
    assert!(decode_site_record(&r.rep.scan(b"site/").await.unwrap()[0].value).is_some());
}

#[test]
fn diff_lists_changed_and_dropped() {
    let mut announced = Announced::new();
    announced.insert("same".into(), SiteRecord::from(&site("same", &[80])));
    announced.insert("edit".into(), SiteRecord::from(&site("edit", &[80])));
    announced.insert("gone".into(), SiteRecord::from(&site("gone", &[80])));
    let now = [site("same", &[80]), site("edit", &[81]), site("new", &[80])];
    let (write, remove) = diff_sites(&now, &announced);
    let names: Vec<_> = write.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["edit", "new"]);
    assert_eq!(remove, ["gone"]);
}

/// A replica that refuses to write one key; everything else goes to the inner replica.
struct Flaky {
    inner: Arc<MemReplica>,
    bad_key: Vec<u8>,
    fails: std::sync::atomic::AtomicUsize,
}

impl Flaky {
    /// Refuses `set_own` and `del_own` of `bad_key` the first `fails` times.
    fn new(inner: Arc<MemReplica>, bad_key: Vec<u8>, fails: usize) -> Arc<Flaky> {
        let fails = std::sync::atomic::AtomicUsize::new(fails);
        Arc::new(Flaky {
            inner,
            bad_key,
            fails,
        })
    }

    #[allow(deprecated)] // `try_update` needs Rust 1.95, above the MSRV (1.94)
    fn refuses(&self, key: &[u8]) -> bool {
        use std::sync::atomic::Ordering::SeqCst;
        key == self.bad_key
            && self
                .fails
                .fetch_update(SeqCst, SeqCst, |n| n.checked_sub(1))
                .is_ok()
    }
}

impl Replica for Flaky {
    fn id(&self) -> ReplicaId {
        self.inner.id()
    }
    fn me(&self) -> PeerId {
        self.inner.me()
    }
    fn set_own(&self, key: &[u8], value: Bytes) -> BoxFuture<'_, NetResult<()>> {
        if self.refuses(key) {
            return Box::pin(async { Err(NetError::Closed) });
        }
        self.inner.set_own(key, value)
    }
    fn del_own(&self, key: &[u8]) -> BoxFuture<'_, NetResult<()>> {
        if self.refuses(key) {
            return Box::pin(async { Err(NetError::Closed) });
        }
        self.inner.del_own(key)
    }
    fn get(&self, a: PeerId, key: &[u8]) -> BoxFuture<'_, NetResult<Option<ReplicaEntry>>> {
        self.inner.get(a, key)
    }
    fn scan(&self, prefix: &[u8]) -> BoxFuture<'_, NetResult<Vec<ReplicaEntry>>> {
        self.inner.scan(prefix)
    }
    fn latest_per_key(&self, p: &[u8]) -> BoxFuture<'_, NetResult<Vec<ReplicaEntry>>> {
        self.inner.latest_per_key(p)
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

#[tokio::test]
async fn failed_write_does_not_stop_other_writes_and_removals() {
    let mut r = rig(vec![
        site("x", &[80]),
        site("good", &[80]),
        site("old", &[80]),
    ]);
    r.run().await.unwrap();
    let healthy = r.doc.clone();
    r.doc = SitesDoc::new(Flaky::new(r.rep.clone(), site_key("bad"), usize::MAX));
    r.table
        .set_sites(vec![site("bad", &[80]), site("good", &[81])]);
    assert!(r.run().await.is_err());
    assert_eq!(r.own_names().await, ["good"]);
    r.doc = healthy;
    r.run().await.unwrap();
    assert_eq!(r.own_names().await, ["bad", "good"]);
}

#[tokio::test]
async fn failed_removal_is_retried() {
    let mut r = rig(vec![site("a", &[80]), site("b", &[81])]);
    r.run().await.unwrap();
    let healthy = r.doc.clone();
    r.doc = SitesDoc::new(Flaky::new(r.rep.clone(), site_key("a"), usize::MAX));
    r.table.set_sites(vec![]);
    assert!(r.run().await.is_err());
    assert_eq!(r.own_names().await, ["a"]);
    r.doc = healthy;
    r.run().await.unwrap();
    assert!(r.own_names().await.is_empty());
}

#[tokio::test]
async fn failed_stale_cleanup_is_retried() {
    let mut r = rig(vec![site("old", &[80])]);
    r.run().await.unwrap();
    let healthy = r.doc.clone();
    r.announced = Announced::new();
    r.cleaned = false;
    r.table.set_sites(vec![site("new", &[81])]);
    r.doc = SitesDoc::new(Flaky::new(r.rep.clone(), site_key("old"), usize::MAX));
    assert!(r.run().await.is_err());
    assert_eq!(r.own_names().await, ["new", "old"]);
    r.doc = healthy;
    r.run().await.unwrap();
    assert_eq!(r.own_names().await, ["new"]);
}

#[tokio::test(start_paused = true)]
async fn failed_write_is_retried_after_30_seconds() {
    let r = rig(vec![site("a", &[80])]);
    let flaky = SitesDoc::new(Flaky::new(r.rep.clone(), site_key("a"), 1));
    let limit = Duration::from_secs(31);
    let _ = tokio::time::timeout(limit, run_site_announce(flaky, r.table.clone())).await;
    assert_eq!(r.own_names().await, ["a"]);
}

#[tokio::test]
async fn failed_write_does_not_stop_a_later_new_write() {
    let mut r = rig(vec![]);
    r.run().await.unwrap();
    let healthy = r.doc.clone();
    r.doc = SitesDoc::new(Flaky::new(r.rep.clone(), site_key("bad"), usize::MAX));
    r.table
        .set_sites(vec![site("bad", &[80]), site("good", &[81])]);
    assert!(r.run().await.is_err());
    assert_eq!(healthy.own_names().await.unwrap(), ["good"]);
}

#[tokio::test]
async fn removed_site_is_written_again_when_it_returns() {
    let mut r = rig(vec![site("a", &[80])]);
    r.run().await.unwrap();
    r.table.set_sites(vec![]);
    r.run().await.unwrap();
    assert!(r.own_names().await.is_empty());
    r.table.set_sites(vec![site("a", &[80])]);
    r.run().await.unwrap();
    assert_eq!(r.own_names().await, ["a"]);
}

#[tokio::test]
async fn stale_cleanup_runs_only_at_the_first_cycle() {
    let mut r = rig(vec![site("a", &[80])]);
    r.run().await.unwrap();
    r.doc.publish(&site("late", &[81])).await.unwrap();
    r.run().await.unwrap();
    assert_eq!(r.own_names().await, ["a", "late"]);
}

#[tokio::test]
async fn own_names_ignores_other_authors() {
    let r = rig(vec![site("mine", &[80])]);
    r.doc.publish(&site("mine", &[80])).await.unwrap();
    let value = crate::ports_sharing::sites::record::encode_site_record(
        &crate::ports_sharing::sites::SiteRecord::from(&site("theirs", &[80])),
    );
    r.rep.put_raw(ReplicaEntry {
        author: peer(7),
        key: site_key("theirs"),
        value: Bytes::from(value),
        ts_micros: 1_000_000,
    });
    assert_eq!(r.own_names().await, ["mine"]);
}
