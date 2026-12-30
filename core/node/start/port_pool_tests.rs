//! The port pool of a network (`NetDirectory`): a dropped connection keeps the streams that are open on it.

use std::sync::Arc;

use crate::exit::traffic::ExitTraffic;
use crate::exit::PeerConnPool;
use crate::node::stack_tests::nets_tests::{setup, slot_a, Fixture, A_TAG};
use crate::proxy::front::nets::*;
use crate::transport::net::contract::secret;
use crate::transport::net::service::PORT;
use crate::transport::net::{
    BoxFuture, NetStack, NetStackBuilder, PeerConn, ServiceHandler, StreamPair,
};
use crate::transport::net_hyper::test_cluster::cluster;
use crate::transport::net_hyper::test_direct::serving;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::task::JoinSet;
use tokio::time::timeout;

/// The real transport: there a connection closes with its last handle, whatever streams it has.
#[tokio::test]
async fn failed_open_keeps_the_other_streams() {
    // given: a network whose pool counts speed, and one open stream on its port pool
    let cl = cluster(3).await;
    let server = serving(&cl, 2).await;
    let _server = NetStackBuilder::new(secret(2))
        .transport(server)
        .serve(PORT, Arc::new(Echo))
        .build()
        .expect("server");
    let client = NetStackBuilder::new(secret(1))
        .transport(serving(&cl, 1).await)
        .build()
        .expect("client");
    let fx = setup().await;
    let entry = entry_of(&fx, client.clone());
    let peer = secret(2).peer_id();
    let mut pair = timeout(
        Duration::from_secs(20),
        entry.ports.open_peer_stream(&client, peer),
    )
    .await
    .expect("in time")
    .expect("stream");
    assert_echo(&mut pair).await;

    // when: the pool drops the connection, as it does after a failed `open`
    let id = entry.ports.cached_id(peer).await.expect("a connection");
    entry.ports.forget(peer, id).await;
    tokio::time::sleep(Duration::from_millis(500)).await;

    // then: the first stream still carries bytes
    assert_echo(&mut pair).await;
}

/// The entry of one network whose configuration has `stack` and a pool with speed counting.
fn entry_of(fx: &Fixture, stack: NetStack) -> NetEntry {
    let mut cfg = fx.config(A_TAG);
    cfg.stack = stack;
    cfg.pool = PeerConnPool::default().with_traffic(ExitTraffic::default());
    let nets = NetDirectory::default();
    nets.put(&slot_a(), cfg);
    nets.entry(&slot_a()).expect("the entry")
}

async fn assert_echo(pair: &mut StreamPair) {
    let talk = async {
        pair.send.write_all(b"ping").await?;
        pair.send.flush().await?;
        let mut got = [0u8; 4];
        pair.recv.read_exact(&mut got).await?;
        std::io::Result::Ok(got)
    };
    let got = timeout(Duration::from_secs(10), talk).await;
    assert_eq!(&got.expect("in time").expect("the stream lives"), b"ping");
}

/// Echoes every stream; the streams end with their connection.
struct Echo;

impl ServiceHandler for Echo {
    fn handle(&self, conn: Arc<dyn PeerConn>) -> BoxFuture<'static, ()> {
        Box::pin(async move {
            let mut streams = JoinSet::new();
            while let Ok(mut pair) = conn.accept().await {
                crate::node::output::spawn_in(&mut streams, async move {
                    let _ = tokio::io::copy(&mut pair.recv, &mut pair.send).await;
                });
            }
        })
    }
}
