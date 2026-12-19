//! A new node whose first bootstrap address is dead: how long it takes to appear in the roster.

use crate::members::network_key::NetworkKey;
use crate::transport::net::contract::secret;
use crate::transport::net::{Discovery, Transport};
use crate::transport::net_hyper::test_cluster::cluster;
use crate::transport::net_hyper::{HyperOpts, HyperTransport};
use crate::transport::net_hyperdht::{HyperDhtDiscovery, Pace, RecordStore, RosterKeys};
use crate::transport::net_mainline::record::{open_as, RECORD_VERSION_KEYS};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::mpsc;
use tokio::time::timeout;

const MS: Duration = Duration::from_millis(1);
const DEAD: &str = "127.0.0.1:1";

fn quick_pace() -> Pace {
    Pace {
        fast_rounds: 1_000_000,
        fast: 300 * MS,
        steady: (300 * MS, 400 * MS),
        steady_with_neighbor: (300 * MS, 400 * MS),
        error_first: 100 * MS,
        error_max: 400 * MS,
        call_limit: Duration::from_secs(300),
        summary_every: Duration::from_secs(600),
    }
}

/// One quick round, then a long rest: the first member must not overwrite the record of the new node.
fn rest_pace() -> Pace {
    Pace {
        fast_rounds: 1,
        steady: (Duration::from_secs(3600), Duration::from_secs(3600)),
        steady_with_neighbor: (Duration::from_secs(3600), Duration::from_secs(3600)),
        ..quick_pace()
    }
}

async fn members(store: &Arc<dyn RecordStore>, keys: &RosterKeys) -> Vec<[u8; 32]> {
    let rec = timeout(Duration::from_secs(30), store.get(&keys.record_key)).await;
    let Ok(Ok(Some(rec))) = rec else {
        return Vec::new();
    };
    match open_as(&keys.seal_key, &rec.value, RECORD_VERSION_KEYS) {
        Ok(roster) => roster.entries.iter().map(|e| e.id).collect(),
        Err(_) => Vec::new(),
    }
}

async fn wait_for(store: &Arc<dyn RecordStore>, keys: &RosterKeys, id: [u8; 32]) {
    while !members(store, keys).await.contains(&id) {
        tokio::time::sleep(50 * MS).await;
    }
}

/// Seconds until node C, started with `first` before the live addresses, is in the roster.
async fn join_time(seed: u8, first: Option<&str>, limit: Duration) -> Duration {
    let cluster = cluster(3).await;
    let opts = |bootstrap| HyperOpts {
        bootstrap: Some(bootstrap),
        ..Default::default()
    };
    let a = HyperTransport::bind(secret(1), opts(cluster.bootstrap()))
        .await
        .expect("node A");
    let keys = RosterKeys::from_subkeys(&NetworkKey::from_bytes([seed; 32]).subkeys());
    let source = |t: &Arc<HyperTransport>, pace| {
        Arc::new(HyperDhtDiscovery::new(t.records(), keys.clone(), Some(t.me())).with_pace(pace))
    };
    let (tx_a, _out_a) = mpsc::channel(16);
    let run_a = crate::node::output::spawn(source(&a, rest_pace()).run_source(tx_a));
    let store = a.records();
    let id_a = *a.me().as_bytes();
    timeout(Duration::from_secs(30), wait_for(&store, &keys, id_a))
        .await
        .expect("A did not publish");
    let mut list: Vec<String> = first.map(String::from).into_iter().collect();
    list.extend(cluster.bootstrap());
    let start = Instant::now();
    let c = HyperTransport::bind(secret(3), opts(list))
        .await
        .expect("node C");
    let (tx_c, _out_c) = mpsc::channel(16);
    let run_c = crate::node::output::spawn(source(&c, Pace::production()).run_source(tx_c));
    let id_c = *c.me().as_bytes();
    timeout(limit, wait_for(&store, &keys, id_c))
        .await
        .expect("C did not join the roster");
    run_a.abort();
    run_c.abort();
    start.elapsed()
}

#[tokio::test]
async fn live_bootstrap_alone_reaches_the_roster_quickly() {
    let took = join_time(0x57, None, Duration::from_secs(10)).await;
    eprintln!("live only: {took:?}");
}

#[tokio::test]
async fn a_dead_first_bootstrap_address_delays_the_roster_by_at_most_20_s() {
    let took = join_time(0x58, Some(DEAD), Duration::from_secs(20)).await;
    eprintln!("dead first: {took:?}");
}
