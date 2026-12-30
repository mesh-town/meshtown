//! Tests of `HyperDhtDiscovery` on `MemRecords`: the shared discovery contract suite and source properties —
//! each key is handed out once, our own is skipped, store errors are survived, the published record
//! carries no hints. Pacing in milliseconds.

use super::*;
use crate::members::network_key::NetworkKey;
use crate::transport::net::contract::discovery::{discovery_contract, feed};
use crate::transport::net::contract::{pid, DiscoveryHarness, SEED_A, SEED_B, SEED_C};
use crate::transport::net::idle;
use crate::transport::net::{BoxFuture, Discovery, NetResult, PeerAddr};
use crate::transport::net_hyperdht::mem::MemRecords;
use crate::transport::net_hyperdht::store::{Record, RecordKey, RecordStore};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

discovery_contract!(hyperdht_harness);

const MS: Duration = Duration::from_millis(1);

fn test_pace() -> Pace {
    Pace {
        fast_rounds: 1_000_000,
        fast: 30 * MS,
        steady: (30 * MS, 40 * MS),
        steady_with_neighbor: (30 * MS, 40 * MS),
        error_first: 10 * MS,
        error_max: 40 * MS,
        call_limit: 300 * MS,
        summary_every: Duration::from_secs(600),
    }
}

fn keys() -> RosterKeys {
    RosterKeys::from_subkeys(&NetworkKey::from_bytes([0x55; 32]).subkeys())
}

/// Discovery suite environment: the sources share one store.
struct HyperDhtHarness {
    store: Arc<MemRecords>,
}

impl DiscoveryHarness for HyperDhtHarness {
    fn reader(&self) -> Arc<dyn Discovery> {
        Arc::new(HyperDhtDiscovery::new(self.store.clone(), keys(), None).with_pace(test_pace()))
    }

    fn publisher(&self, seed: u8) -> Arc<dyn Discovery> {
        let me = Some(pid(seed));
        Arc::new(HyperDhtDiscovery::new(self.store.clone(), keys(), me).with_pace(test_pace()))
    }
}

fn hyperdht_harness() -> HyperDhtHarness {
    HyperDhtHarness {
        store: Arc::new(MemRecords::new()),
    }
}

fn source_over(store: Arc<dyn RecordStore>, me: Option<u8>) -> Arc<HyperDhtDiscovery> {
    Arc::new(HyperDhtDiscovery::new(store, keys(), me.map(pid)).with_pace(test_pace()))
}

async fn stored(
    store: &dyn RecordStore,
) -> Vec<crate::transport::net_mainline::record::RosterEntry> {
    let (r, _) = roster::read(store, &keys())
        .await
        .expect("read")
        .expect("record exists");
    r.entries
}

async fn collect(
    rx: &mut tokio::sync::mpsc::Receiver<PeerAddr>,
    window: Duration,
) -> Vec<PeerAddr> {
    let mut got = Vec::new();
    let _ = tokio::time::timeout(window, async {
        while let Some(a) = rx.recv().await {
            got.push(a);
        }
    })
    .await;
    got
}

#[tokio::test]
async fn run_reports_each_key_once() {
    let store = Arc::new(MemRecords::new());
    seed_key(&store, SEED_A).await;
    seed_key(&store, SEED_B).await;
    let (tx, mut rx) = tokio::sync::mpsc::channel(64);
    let task = crate::node::output::spawn(source_over(store, Some(SEED_C)).run_source(tx));
    let got = collect(&mut rx, Duration::from_millis(400)).await;
    task.abort();
    let mut ids: Vec<_> = got.iter().map(|a| a.id).collect();
    ids.sort_by_key(|i| *i.as_bytes());
    let mut want = vec![pid(SEED_A), pid(SEED_B)];
    want.sort_by_key(|i| *i.as_bytes());
    assert_eq!(ids, want, "each key once over several rounds");
}

#[tokio::test]
async fn run_skips_own_key() {
    let store = Arc::new(MemRecords::new());
    let a = source_over(store.clone(), Some(SEED_A));
    seed_key(&store, SEED_B).await;
    let (tx, mut rx) = tokio::sync::mpsc::channel(64);
    let task = crate::node::output::spawn(a.run_source(tx));
    let got = collect(&mut rx, Duration::from_millis(300)).await;
    task.abort();
    assert!(
        got.iter().all(|x| x.id != pid(SEED_A)),
        "own key handed out: {got:?}"
    );
    assert!(got.iter().any(|x| x.id == pid(SEED_B)));
}

#[tokio::test]
async fn run_backs_off_on_errors_then_recovers() {
    let store = Arc::new(MemRecords::new());
    seed_key(&store, SEED_A).await;
    store.fail_next(3);
    let reader = source_over(store, None);
    let mut found = feed(&(reader as Arc<dyn Discovery>));
    assert!(
        found.sees(pid(SEED_A)).await,
        "key not found after three errors"
    );
}

#[tokio::test]
async fn published_record_has_no_hints() {
    let store = Arc::new(MemRecords::new());
    let a = source_over(store.clone(), Some(SEED_A));
    let (tx, mut rx) = tokio::sync::mpsc::channel(64);
    let task = crate::node::output::spawn(a.run_source(tx));
    let _ = collect(&mut rx, Duration::from_millis(100)).await;
    task.abort();
    let entries = stored(&*store).await;
    assert!(entries.iter().any(|e| e.id == *pid(SEED_A).as_bytes()));
    assert!(entries
        .iter()
        .all(|e| e.relay.is_none() && e.addrs.is_empty()));
}

#[test]
fn node_source_is_hyperdht() {
    let sub = NetworkKey::from_bytes([0x55; 32]).subkeys();
    let s = node_source(
        &sub,
        pid(SEED_A),
        Arc::new(MemRecords::new()),
        Arc::new(AtomicUsize::new(0)),
        None,
    );
    assert_eq!(s.name(), "hyperdht");
}

/// Puts the key of node `seed` into the record, as a publishing round of that node would.
async fn seed_key(store: &Arc<MemRecords>, seed: u8) {
    let (unix, ms) = now_unix_secs_and_ms();
    roster::publish_round(&**store, &keys(), pid(seed), unix, ms)
        .await
        .expect("seed key");
}

fn recorder() -> (RoundOutcomeFn, Arc<std::sync::Mutex<Vec<DhtRoundOutcome>>>) {
    let log = Arc::new(std::sync::Mutex::new(Vec::new()));
    let sink = log.clone();
    (Arc::new(move |s| sink.lock().unwrap().push(s)), log)
}

#[tokio::test]
async fn reader_reports_read_with_member_count() {
    let store = Arc::new(MemRecords::new());
    seed_key(&store, SEED_A).await;
    seed_key(&store, SEED_B).await;
    let (f, log) = recorder();
    let reader = Arc::new(
        HyperDhtDiscovery::new(store, keys(), None)
            .with_pace(test_pace())
            .with_round_outcome(f),
    );
    let (tx, mut rx) = tokio::sync::mpsc::channel(64);
    let task = crate::node::output::spawn(reader.run_source(tx));
    let _ = collect(&mut rx, Duration::from_millis(150)).await;
    task.abort();
    let first = log.lock().unwrap()[0];
    assert_eq!(
        first,
        DhtRoundOutcome {
            read: true,
            members: 2,
            others: 2,
            published: false,
            table: None,
        }
    );
}

#[tokio::test]
async fn get_error_reports_not_read() {
    let store = Arc::new(MemRecords::new());
    store.fail_next(2);
    let (f, log) = recorder();
    let reader = Arc::new(
        HyperDhtDiscovery::new(store, keys(), None)
            .with_pace(test_pace())
            .with_round_outcome(f),
    );
    let (tx, mut rx) = tokio::sync::mpsc::channel(64);
    let task = crate::node::output::spawn(reader.run_source(tx));
    let _ = collect(&mut rx, Duration::from_millis(15)).await;
    task.abort();
    let seen = log.lock().unwrap().clone();
    assert!(!seen.is_empty());
    assert_eq!(
        seen[0],
        DhtRoundOutcome {
            read: false,
            members: 0,
            others: 0,
            published: false,
            table: None,
        }
    );
}

#[tokio::test]
async fn publisher_reports_published() {
    let (f, log) = recorder();
    let a = Arc::new(
        HyperDhtDiscovery::new(Arc::new(MemRecords::new()), keys(), Some(pid(SEED_A)))
            .with_pace(test_pace())
            .with_round_outcome(f),
    );
    let (tx, mut rx) = tokio::sync::mpsc::channel(64);
    let task = crate::node::output::spawn(a.run_source(tx));
    let _ = collect(&mut rx, Duration::from_millis(100)).await;
    task.abort();
    assert_eq!(
        log.lock().unwrap()[0],
        DhtRoundOutcome {
            read: true,
            members: 1,
            others: 0,
            published: true,
            table: None,
        }
    );
}

#[path = "source_account_tests.rs"]
mod account;

/// A store that counts reads.
struct ReadCounting {
    inner: MemRecords,
    gets: AtomicUsize,
}

impl RecordStore for ReadCounting {
    fn get(&self, key: &RecordKey) -> BoxFuture<'_, NetResult<Option<Record>>> {
        self.gets.fetch_add(1, Ordering::SeqCst);
        self.inner.get(key)
    }

    fn put(&self, key: &RecordKey, value: Vec<u8>, seq: u64) -> BoxFuture<'_, NetResult<()>> {
        self.inner.put(key, value, seq)
    }
}

#[tokio::test(start_paused = true)]
async fn rounds_slow_down_while_neighbor_lives() {
    let store = Arc::new(ReadCounting {
        inner: MemRecords::new(),
        gets: AtomicUsize::new(0),
    });
    let neighbors = Arc::new(AtomicUsize::new(1));
    let pace = Pace {
        fast_rounds: 1,
        fast: 10 * MS,
        steady: (100 * MS, 100 * MS),
        steady_with_neighbor: (1000 * MS, 1000 * MS),
        ..test_pace()
    };
    let source = Arc::new(
        HyperDhtDiscovery::new(store.clone(), keys(), None)
            .with_pace(pace)
            .with_neighbors(neighbors.clone()),
    );
    let (tx, _rx) = tokio::sync::mpsc::channel(8);
    let task = crate::transport::net::task_label::spawn(async move { source.run_rounds(tx).await });
    let gets = || store.gets.load(Ordering::SeqCst);

    tokio::time::sleep(500 * MS).await;
    assert_eq!(
        gets(),
        2,
        "with a neighbor only the fast round and one steady round ran"
    );

    neighbors.store(0, Ordering::Relaxed);
    tokio::time::sleep(650 * MS).await;
    assert_eq!(
        gets(),
        4,
        "without a neighbor the steady pause is the short one"
    );
    task.abort();
}

/// A read-only source with a 30 s pause, on an idle node; returns its store and its task.
fn idle_source() -> (Arc<ReadCounting>, tokio::task::JoinHandle<()>) {
    let store = Arc::new(ReadCounting {
        inner: MemRecords::new(),
        gets: AtomicUsize::new(0),
    });
    let pace = Pace {
        fast: 30_000 * MS,
        ..test_pace()
    };
    let source = Arc::new(HyperDhtDiscovery::new(store.clone(), keys(), None).with_pace(pace));
    let (tx, mut rx) = tokio::sync::mpsc::channel(8);
    let task = crate::transport::net::task_label::spawn(async move {
        tokio::join!(source.run_rounds(tx), rx.recv());
    });
    (store, task)
}

#[tokio::test(start_paused = true)]
async fn rounds_start_on_the_beat_in_idle_mode() {
    idle::process().set(true);
    let (store, task) = idle_source();
    let gets = || store.gets.load(Ordering::SeqCst);
    tokio::time::sleep(39_000 * MS).await;
    assert_eq!(gets(), 1, "the pause ended, the beat did not come");
    tokio::time::sleep(2_000 * MS).await;
    assert_eq!(gets(), 2);
    task.abort();
    idle::process().set(false);
}

#[tokio::test(start_paused = true)]
async fn first_round_does_not_wait_for_the_beat() {
    idle::process().set(true);
    tokio::time::sleep(5_000 * MS).await;
    let (store, task) = idle_source();
    tokio::time::sleep(MS).await;
    assert_eq!(store.gets.load(Ordering::SeqCst), 1);
    task.abort();
    idle::process().set(false);
}
