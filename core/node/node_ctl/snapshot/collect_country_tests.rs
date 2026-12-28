//! The wire "country from the network document → `collect()` → `peers` row" checked with a real node on
//! loopback (modelled on `collect_tests.rs`): the assembly rule itself (`countries[id]` → `country`)
//! is already checked by `build_country_tests.rs`; here the point is that `collect` really reads
//! `geoip::read_countries` and not a stub.

use super::*;

use crate::members::network_key::NetworkKey;
use crate::node::output;
use crate::node::NodeConfig;
use crate::site_checks::geoip::{self, Country};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn collect_reads_own_country_from_document() {
    let key = NetworkKey::generate().unwrap();
    let node = crate::node::start_node(NodeConfig::for_loopback_test(key))
        .await
        .unwrap();

    geoip::announce_country(
        &*node.domains.shared_replica(),
        Country::parse("RU").unwrap(),
    )
    .await
    .expect("the country should be written to the network document");

    let collected = collect(&node, None, &mut DocCache::default()).await;
    let own = collected
        .snap
        .peers
        .iter()
        .find(|p| p.id == output::short_peer_id(&node.id))
        .expect("the own row should be in peers");
    assert_eq!(
        own.country,
        Some("RU".to_string()),
        "collect should read the country from the network document, not return a stub"
    );

    node.shutdown().await;
}

#[tokio::test]
async fn collect_reads_the_chosen_exit_country_from_the_route() {
    let key = NetworkKey::generate().unwrap();
    let mut cfg = NodeConfig::for_loopback_test(key);
    cfg.settings.route_country = Country::parse("RU");
    let node = crate::node::start_node(cfg).await.expect("node start");

    let collected = collect(&node, None, &mut DocCache::default()).await;

    assert_eq!(collected.snap.route.country.as_deref(), Some("RU"));
    node.shutdown().await;
}

#[tokio::test]
async fn a_country_shows_the_refusals_of_any_exit_of_the_network() {
    let key = NetworkKey::generate().unwrap();
    let mut cfg = NodeConfig::for_loopback_test(key);
    cfg.settings.route_country = Country::parse("RU");
    let node = crate::node::start_node(cfg).await.expect("node start");
    let exit = crate::transport::net::NodeSecret::from_bytes(&[5u8; 32]).peer_id();
    for _ in 0..20 {
        let busy = crate::exit::Answer::Busy;
        node.proxy.pool.note_answer(exit, busy, Instant::now());
    }

    let turned_away = turned_away_of(&node, &[(exit, true)].into_iter().collect());

    assert!(turned_away.contains_key(&exit));
    node.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn collect_marks_the_busy_exit_of_the_country() {
    let key = NetworkKey::generate().unwrap();
    let mut cfg = NodeConfig::for_loopback_test(key.clone());
    cfg.settings.route_country = Country::parse("RU");
    let a = crate::node::start_node(cfg).await.expect("node start");
    let b = crate::node::start_node(NodeConfig::for_loopback_test(key))
        .await
        .expect("node start");
    a.introduce(crate::transport::net::PeerAddr::new(b.id))
        .await;
    geoip::announce_country(&*b.domains.shared_replica(), Country::parse("RU").unwrap())
        .await
        .expect("the country should be written to the network document");
    for _ in 0..20 {
        let busy = crate::exit::Answer::Busy;
        a.proxy.pool.note_answer(b.id, busy, Instant::now());
    }

    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(30);
    let row = loop {
        let snap = collect(&a, None, &mut DocCache::default()).await.snap;
        match snap.route.exits.into_iter().next() {
            Some(row) => break row,
            None => assert!(tokio::time::Instant::now() < deadline, "no exit row"),
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    };

    assert!(row.by_country && row.busy);
    assert!(row.turned_away.is_some());
    a.shutdown().await;
    b.shutdown().await;
}
