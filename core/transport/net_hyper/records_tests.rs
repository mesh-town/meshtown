//! Record store on a loopback cluster: a "write — read" round trip through two different nodes.

use crate::members::network_key::NetworkKey;
use crate::transport::net::addr::PeerAddr;
use crate::transport::net::contract::secret;
use crate::transport::net::{Discovery, Transport};
use crate::transport::net_hyper::test_cluster::{cluster, Cluster};
use crate::transport::net_hyper::{HyperOpts, HyperTransport};
use crate::transport::net_hyperdht::{
    HyperDhtDiscovery, Pace, Record, RecordKey, RecordStore, RosterKeys,
};
use crate::transport::net_mainline::record::{open_as, RECORD_VERSION_KEYS};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;
use tokio::time::timeout;

const WITHIN: Duration = Duration::from_secs(30);

struct Pair {
    _cluster: Cluster,
    a: Arc<dyn RecordStore>,
    b: Arc<dyn RecordStore>,
}

async fn pair() -> Pair {
    let cluster = cluster(3).await;
    let opts = || HyperOpts {
        bootstrap: Some(cluster.bootstrap()),
        ..Default::default()
    };
    let a = HyperTransport::bind(secret(1), opts())
        .await
        .expect("node A");
    let b = HyperTransport::bind(secret(2), opts())
        .await
        .expect("node B");
    Pair {
        _cluster: cluster,
        a: a.records(),
        b: b.records(),
    }
}

fn key(n: u8) -> RecordKey {
    RecordKey::from_seed([n; 32])
}

#[tokio::test]
async fn put_then_get_round_trip() {
    let p = pair().await;
    timeout(WITHIN, p.a.put(&key(7), b"v".to_vec(), 5))
        .await
        .expect("put hung")
        .expect("put");
    let got = timeout(WITHIN, p.b.get(&key(7)))
        .await
        .expect("get hung")
        .expect("get");
    assert_eq!(
        got,
        Some(Record {
            seq: 5,
            value: b"v".to_vec()
        })
    );
}

#[tokio::test]
async fn get_missing_is_none() {
    let p = pair().await;
    let got = timeout(WITHIN, p.b.get(&key(8)))
        .await
        .expect("get hung")
        .expect("get");
    assert_eq!(got, None);
}

#[tokio::test]
async fn lower_seq_does_not_replace() {
    let p = pair().await;
    timeout(WITHIN, p.a.put(&key(9), b"new".to_vec(), 9))
        .await
        .expect("put 9 hung")
        .expect("put 9");
    let _ = timeout(WITHIN, p.a.put(&key(9), b"old".to_vec(), 3))
        .await
        .expect("put 3 hung");
    let got = timeout(WITHIN, p.b.get(&key(9)))
        .await
        .expect("get hung")
        .expect("get");
    assert_eq!(
        got,
        Some(Record {
            seq: 9,
            value: b"new".to_vec()
        })
    );
}

const MS: Duration = Duration::from_millis(1);

fn quick_pace() -> Pace {
    Pace {
        fast_rounds: 1_000_000,
        fast: 300 * MS,
        steady: (300 * MS, 400 * MS),
        steady_with_neighbor: (300 * MS, 400 * MS),
        error_first: 100 * MS,
        error_max: 400 * MS,
        call_limit: 10 * WITHIN,
        summary_every: Duration::from_secs(600),
    }
}

async fn seen(out: &mut mpsc::Receiver<PeerAddr>, want: &PeerAddr) {
    while let Some(addr) = out.recv().await {
        if addr.id == want.id {
            return;
        }
    }
    panic!("source channel closed, the key did not arrive");
}

#[tokio::test]
async fn two_nodes_find_each_other_through_record() {
    let cluster = cluster(3).await;
    let opts = || HyperOpts {
        bootstrap: Some(cluster.bootstrap()),
        ..Default::default()
    };
    let a = HyperTransport::bind(secret(1), opts())
        .await
        .expect("node A");
    let b = HyperTransport::bind(secret(2), opts())
        .await
        .expect("node B");
    let keys = RosterKeys::from_subkeys(&NetworkKey::from_bytes([0x55; 32]).subkeys());
    let source = |t: &Arc<HyperTransport>| {
        Arc::new(
            HyperDhtDiscovery::new(t.records(), keys.clone(), Some(t.me())).with_pace(quick_pace()),
        )
    };
    let (src_a, src_b) = (source(&a), source(&b));
    let (tx_a, mut out_a) = mpsc::channel(16);
    let (tx_b, mut out_b) = mpsc::channel(16);
    let run_a = crate::node::output::spawn(src_a.run_source(tx_a));
    let run_b = crate::node::output::spawn(src_b.run_source(tx_b));
    timeout(WITHIN, seen(&mut out_a, &PeerAddr::new(b.me())))
        .await
        .expect("A did not see B");
    timeout(WITHIN, seen(&mut out_b, &PeerAddr::new(a.me())))
        .await
        .expect("B did not see A");
    run_a.abort();
    run_b.abort();
}

#[tokio::test]
async fn table_size_positive_after_bootstrap() {
    let p = pair().await;
    // a round trip through the cluster teaches the node its neighbours
    let _ = timeout(WITHIN, p.a.get(&key(9))).await.expect("get hung");
    let mut n = None;
    for _ in 0..50 {
        n = timeout(WITHIN, p.a.table_size())
            .await
            .expect("table_size hung");
        if n.is_some_and(|n| n >= 1) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(n.is_some_and(|n| n >= 1), "table size: {n:?}");
}

fn member_ids(rec: Option<Record>, keys: &RosterKeys) -> Option<Vec<[u8; 32]>> {
    let rec = rec?;
    let roster = open_as(&keys.seal_key, &rec.value, RECORD_VERSION_KEYS).ok()?;
    Some(roster.entries.iter().map(|e| e.id).collect())
}

async fn members(store: &Arc<dyn RecordStore>, keys: &RosterKeys) -> Option<Vec<[u8; 32]>> {
    let rec = timeout(WITHIN, store.get(&keys.record_key))
        .await
        .expect("get hung")
        .expect("get");
    member_ids(rec, keys)
}

/// Waits until the roster holds every wanted key. Fails when `keep` leaves a read, once it had been there.
async fn roster_holds(
    store: &Arc<dyn RecordStore>,
    keys: &RosterKeys,
    want: &[[u8; 32]],
    keep: [u8; 32],
) {
    let mut kept = false;
    loop {
        let ids = members(store, keys).await.unwrap_or_default();
        assert!(!kept || ids.contains(&keep), "a live key left the roster");
        kept |= ids.contains(&keep);
        if want.iter().all(|w| ids.contains(w)) {
            return;
        }
        tokio::time::sleep(20 * MS).await;
    }
}

#[tokio::test]
async fn fresh_node_keeps_existing_roster() {
    let cluster = cluster(3).await;
    let opts = |bootstrap| HyperOpts {
        bootstrap: Some(bootstrap),
        ..Default::default()
    };
    let a = HyperTransport::bind(secret(1), opts(cluster.bootstrap()))
        .await
        .expect("node A");
    let b = HyperTransport::bind(secret(2), opts(cluster.bootstrap()))
        .await
        .expect("node B");
    let keys = RosterKeys::from_subkeys(&NetworkKey::from_bytes([0x56; 32]).subkeys());
    let source = |t: &Arc<HyperTransport>| {
        Arc::new(
            HyperDhtDiscovery::new(t.records(), keys.clone(), Some(t.me())).with_pace(quick_pace()),
        )
    };
    let (tx_a, _out_a) = mpsc::channel(16);
    let (tx_b, _out_b) = mpsc::channel(16);
    let run_a = crate::node::output::spawn(source(&a).run_source(tx_a));
    let run_b = crate::node::output::spawn(source(&b).run_source(tx_b));
    let (id_a, id_b) = (*a.me().as_bytes(), *b.me().as_bytes());
    let store = b.records();
    timeout(WITHIN, roster_holds(&store, &keys, &[id_a, id_b], id_a))
        .await
        .expect("A and B did not meet");
    // C publishes its first round at once, before its start-up walk ends
    let c = HyperTransport::bind(secret(3), opts(cluster.bootstrap()))
        .await
        .expect("node C");
    let (tx_c, _out_c) = mpsc::channel(16);
    let run_c = crate::node::output::spawn(source(&c).run_source(tx_c));
    let id_c = *c.me().as_bytes();
    timeout(WITHIN, roster_holds(&store, &keys, &[id_a, id_c], id_a))
        .await
        .expect("C did not join the roster");
    run_a.abort();
    run_b.abort();
    run_c.abort();
}
