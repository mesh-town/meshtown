use super::dht_factory;
use crate::node::machine_memory::RecvWindow;
use crate::transport::net::contract::secret;
use crate::transport::net::transport::Transport;
use crate::transport::net_hyper::{HyperOpts, HyperTransport};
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

/// The announcement task holds the receiver of this transport's close signal and lets it go on `close`.
/// The only bootstrap node never answers, so the close comes while `listen` runs.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn announce_task_watches_the_close_of_its_transport() {
    let silent = std::net::UdpSocket::bind("127.0.0.1:0").expect("silent socket");
    let opts = HyperOpts {
        bootstrap: Some(vec![silent.local_addr().unwrap().to_string()]),
        ..Default::default()
    };
    let node = HyperTransport::bind(secret(72), opts).await.expect("node");
    assert_eq!(node.closed.receiver_count(), 1);
    node.close().await;
    tokio::time::timeout(Duration::from_secs(10), node.closed.closed())
        .await
        .expect("the announcement task did not end");
    assert_eq!(node.closed.receiver_count(), 0);
}
