use super::dht_factory;
use crate::node::machine_memory::RecvWindow;
use crate::transport::net::contract::secret;
use crate::transport::net::id::PeerId;
use crate::transport::net::idle::{self, IDLE_DEAD_AFTER};
use crate::transport::net::outside_addr::OutsideAddr;
use crate::transport::net::transport::Transport;
use crate::transport::net_hyper::table::SessionKey;
use crate::transport::net_hyper::test_cluster::{cluster_on, lan_address};
use crate::transport::net_hyper::test_direct::isolated;
use crate::transport::net_hyper::{HyperOpts, HyperTransport};
use std::net::Ipv4Addr;
use std::time::Duration;

fn opts_with(recv_window: RecvWindow) -> HyperOpts {
    HyperOpts {
        bootstrap: Some(vec!["127.0.0.1:1".into()]),
        recv_window,
        ..Default::default()
    }
}

#[test]
fn dht_factory_takes_the_window_of_the_options() {
    // given: a fixed window
    let fixed = RecvWindow {
        max_bytes: 262_144,
        budget_bytes: None,
    };
    // then: the factory limits follow it, with no budget and no rule
    let limits = dht_factory(&opts_with(fixed)).stream_limits;
    assert_eq!(limits.recv_window_max, Some(262_144));
    assert_eq!(limits.recv_budget, None);
    assert!(!limits.recv_window_auto);

    // given: the rule with a 2 MiB budget
    let auto = RecvWindow {
        max_bytes: 4_194_304,
        budget_bytes: Some(2 * 1024 * 1024),
    };
    // then: the factory limits carry the budget and the rule
    let limits = dht_factory(&opts_with(auto)).stream_limits;
    assert_eq!(limits.recv_window_max, Some(4_194_304));
    assert_eq!(limits.recv_budget, Some(2_097_152));
    assert!(limits.recv_window_auto);
}

/// The announcement task and the idle task hold a receiver of this transport's close signal and let it go on `close`.
/// The only bootstrap node never answers, so the close comes while `listen` runs.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn announce_task_watches_the_close_of_its_transport() {
    let silent = std::net::UdpSocket::bind("127.0.0.1:0").expect("silent socket");
    let opts = HyperOpts {
        bootstrap: Some(vec![silent.local_addr().unwrap().to_string()]),
        ..Default::default()
    };
    let node = HyperTransport::bind(secret(72), opts).await.expect("node");
    assert_eq!(node.closed.receiver_count(), 2);
    node.close().await;
    tokio::time::timeout(Duration::from_secs(10), node.closed.closed())
        .await
        .expect("a task did not end");
    assert_eq!(node.closed.receiver_count(), 0);
}

/// With the network watch, one more task holds the close signal: the watch of the outside address. The bootstrap node
/// never answers, so the node has no address to note.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn outside_watch_starts_with_the_network_watch() {
    let silent = std::net::UdpSocket::bind("127.0.0.1:0").expect("silent socket");
    let opts = HyperOpts {
        bootstrap: Some(vec![silent.local_addr().unwrap().to_string()]),
        watch_net: true,
        ..Default::default()
    };
    let node = HyperTransport::bind(secret(77), opts).await.expect("node");
    // announcement, idle mode, network watch, outside address
    assert_eq!(node.closed.receiver_count(), 4);
    node.close().await;
    tokio::time::timeout(Duration::from_secs(10), node.closed.closed())
        .await
        .expect("a task did not end");
    assert_eq!(node.closed.receiver_count(), 0);
}

/// The node takes its address from the answers of three other nodes. The cluster is on the LAN address: with loopback
/// bootstrap nodes only, the library treats the node as not behind a NAT and gives no address.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn outside_watch_notes_the_address_of_the_node() {
    let lan = lan_address();
    let cluster = cluster_on(&lan, 4).await;
    let opts = HyperOpts {
        bootstrap: Some(cluster.bootstrap()),
        ..Default::default()
    };
    let node = HyperTransport::bind(secret(78), opts).await.expect("node");
    let store: &'static OutsideAddr = Box::leak(Box::new(OutsideAddr::new()));
    node.watch_outside_address(store);
    let noted = async {
        while store.current().is_none() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(15), noted)
        .await
        .expect("no address");
    assert_eq!(store.current(), lan.parse::<Ipv4Addr>().ok());
    node.close().await;
}

/// An idle session of the table reaches the streams of the node, and only those to its peer.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_idle_session_sets_the_silence_limit_and_the_quiet_of_the_node() {
    let node = isolated(73).await;
    let (peer, other) = (secret(74).peer_id(), secret(75).peer_id());
    let key = SessionKey {
        peer,
        session: 1,
        numbered_by_us: true,
    };
    let limit_of = |id: PeerId| node.node.silence_limit(*id.as_bytes());
    let quiet = |id: PeerId| node.node.is_quiet(*id.as_bytes());
    node.ctx.sessions.set_peer_idle(key, true);
    assert_eq!(limit_of(peer), Some(IDLE_DEAD_AFTER));
    assert_eq!(limit_of(other), None);
    assert!(quiet(peer) && !quiet(other));
    node.ctx.sessions.remove(key);
    assert_eq!(limit_of(peer), None);
    assert!(!quiet(peer));
    node.close().await;
}

/// The switch of the process reaches the library. The switch goes back at the end, for a run of all tests in one process.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_idle_mode_of_the_process_puts_the_node_on_the_beat() {
    let node = isolated(76).await;
    let turns = |on: bool| {
        let library = node.node.clone();
        async move {
            while library.on_beat() != on {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        }
    };
    for on in [true, false] {
        idle::process().set(on);
        tokio::time::timeout(Duration::from_secs(5), turns(on))
            .await
            .expect("the library did not follow the switch");
    }
    node.close().await;
}
