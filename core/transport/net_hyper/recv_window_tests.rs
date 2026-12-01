//! A direct link under each receive-window rule: 8 MiB written by one node reach the other whole,
//! and the stream closes. One run uses the rule with a 2 MiB budget, the other a fixed 256 KiB window.

use crate::node::machine_memory::RecvWindow;
use crate::transport::net::transport::Transport;
use crate::transport::net_hyper::test_cluster::cluster_on;
use crate::transport::net_hyper::test_direct::{connect_within, direct_addr, serving_with_window};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::time::timeout;

const TOTAL: usize = 8 * 1024 * 1024;
const LIMIT: Duration = Duration::from_secs(60);

async fn moves_the_data_whole(window: RecvWindow) {
    // given: two nodes with the same window rule, A dials B directly
    let cluster = cluster_on("127.0.0.1", 4).await;
    let a = serving_with_window(&cluster, 1, window).await;
    let b = serving_with_window(&cluster, 2, window).await;
    let to = direct_addr(&b).await;
    let conn = connect_within(&a, &to, Duration::from_secs(20))
        .await
        .expect("direct link");
    let (_, theirs) = timeout(LIMIT, b.accept())
        .await
        .expect("accept in time")
        .expect("the node accepts");
    let mut mine = conn.open().await.expect("stream opens");
    let mut far = timeout(LIMIT, theirs.accept())
        .await
        .expect("stream accepted in time")
        .expect("stream arrives");

    // when: A writes 8 MiB and closes the stream
    let writer = crate::node::output::spawn(async move {
        let chunk = vec![7u8; 64 * 1024];
        for _ in 0..TOTAL / chunk.len() {
            mine.send.write_all(&chunk).await.expect("write");
        }
        mine.send.shutdown().await.expect("close the stream");
        mine
    });

    // then: B reads every byte up to the end of the stream
    let mut got = 0usize;
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = timeout(LIMIT, far.recv.read(&mut buf))
            .await
            .expect("read in time")
            .expect("read");
        if n == 0 {
            break;
        }
        got += n;
    }
    assert_eq!(got, TOTAL);
    drop(writer.await);
}

#[tokio::test]
async fn eight_mib_arrive_under_the_rule_with_a_budget() {
    let window = RecvWindow {
        max_bytes: 4_194_304,
        budget_bytes: Some(2 * 1024 * 1024),
    };
    moves_the_data_whole(window).await;
}

#[tokio::test]
async fn eight_mib_arrive_under_a_fixed_window() {
    let window = RecvWindow {
        max_bytes: 262_144,
        budget_bytes: None,
    };
    moves_the_data_whole(window).await;
}
