//! A node with the address of its neighbour in the cache reaches it while the DHT is dead.

use std::net::SocketAddr;
use std::time::Duration;

use meshtown_core::members::network_key::NetworkKey;
use meshtown_core::node::{self, NodeConfig};
use meshtown_core::transport::net::{service, AddrHint, NodeSecret, PeerAddr, Transport};
use meshtown_core::transport::net_hyper::{HyperOpts, HyperTransport};
use meshtown_core::transport::net_mainline;
use meshtown_core::transport::peers_cache::{self, peers_cache_path_beside, PeersCache};

/// A dead DHT for every node of this process. One test per file, so no other test sees the variable.
const DEAD_BOOTSTRAP: &str = "127.0.0.1:1";

#[test]
fn a_cached_neighbour_is_dialed_without_the_dht() {
    std::env::set_var("TOWNJUMP_BOOTSTRAP", DEAD_BOOTSTRAP);
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(4)
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(dial_from_cache());
}

async fn dial_from_cache() {
    let opts = HyperOpts {
        bootstrap: Some(vec![DEAD_BOOTSTRAP.into()]),
        ..Default::default()
    };
    let neighbour = HyperTransport::bind(NodeSecret::from_bytes(&[7; 32]), opts)
        .await
        .expect("the neighbour came up");
    neighbour.serve(&[service::SYNC, service::REPLICA, service::AUTH]);
    let port = neighbour.local_port().await.expect("DHT socket port");
    let key = NetworkKey::from_bytes([43; 32]);
    let dir = std::env::temp_dir().join(format!("mesh-cache-dial-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let cache_path = peers_cache_path_beside(&dir.join("config.json"));
    let now = net_mainline::unix_now();
    let at = PeerAddr {
        id: neighbour.me(),
        hints: vec![AddrHint::Ip(SocketAddr::from(([127, 0, 0, 1], port)))],
    };
    let mut cache = PeersCache::load(cache_path.as_deref(), &key.subkeys().network_id_hex(), now);
    let entry = peers_cache::entry_for(Some(&at), at.id, None, now);
    assert!(cache.remember(entry, now), "the cache must take the entry");
    cache.save().expect("save");
    let mut cfg = NodeConfig::for_loopback_test(key);
    cfg.test_net = None;
    cfg.settings.net_choice.transports = vec!["hyper".into()];
    cfg.peers_cache_path = cache_path;
    let started = tokio::time::Instant::now();
    let node = node::start_node(cfg).await.expect("the node starts");
    let left = Duration::from_secs(10).saturating_sub(started.elapsed());
    let session = tokio::time::timeout(left, neighbour.accept()).await;
    let (_, conn) = session
        .expect("no dial within 10 s of the start")
        .expect("the neighbour is open");
    assert_eq!(conn.peer(), node.id);
    node.shutdown().await;
    neighbour.close().await;
    let _ = std::fs::remove_dir_all(&dir);
}
