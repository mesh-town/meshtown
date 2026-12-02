//! Integration tests for the browser probe mark: a request to `http://meshtown/_probe/<id>` through the real
//! proxy front is noted by the node.
//!
//! What it does: sends the mark through SOCKS5 and through the HTTP proxy and asks `ProxyFront::probes()`;
//! an other id is not seen; the mark on `x.meshtown` is not noted.
//! What it does not do: does not check the page markup, the API route or the PAC file.
//! Links: `meshtown_core::proxy::ProxyFront`; the harness is `core/tests/common/socks_pair.rs`.

#[path = "common/socks_pair.rs"]
mod common;

use std::net::SocketAddr;
use std::time::Duration;

use meshtown_core::members::network_key::NetworkKey;
use meshtown_core::node::{self, NodeConfig};
use meshtown_core::proxy::socks5;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::timeout;

use common::front_for;

const ID: &str = "00112233445566778899aabbccddeeff";
const OTHER: &str = "ffeeddccbbaa99887766554433221100";

async fn setup() -> (meshtown_core::proxy::ProxyFront, SocketAddr) {
    let mut cfg = NodeConfig::for_loopback_test(NetworkKey::generate().unwrap());
    cfg.settings.exit_enabled = false;
    let node = node::start_node(cfg).await.unwrap();
    let front = front_for(&node).await;
    std::mem::forget(node);
    let proxy = front.addr().expect("the proxy port must be up");
    (front, proxy)
}

async fn read_all(s: &mut TcpStream) -> String {
    let mut out = Vec::new();
    timeout(Duration::from_secs(15), s.read_to_end(&mut out))
        .await
        .expect("the connection did not close within 15 s")
        .unwrap();
    String::from_utf8_lossy(&out).into_owned()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn socks5_probe_is_seen_and_other_id_is_not() {
    // given
    let (front, proxy) = setup().await;

    // when
    let mut s = socks5::client_connect(proxy, "meshtown", 80).await.unwrap();
    let request = format!("GET /_probe/{ID} HTTP/1.1\r\nHost: meshtown\r\n\r\n");
    s.write_all(request.as_bytes()).await.unwrap();
    let reply = read_all(&mut s).await;

    // then
    assert!(reply.starts_with("HTTP/1.1 204 "), "reply: {reply}");
    assert!(front.probes().seen(ID));
    assert!(!front.probes().seen(OTHER));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn http_proxy_probe_is_seen_and_other_id_is_not() {
    // given
    let (front, proxy) = setup().await;

    // when
    let mut s = TcpStream::connect(proxy).await.unwrap();
    let request = format!(
        "GET http://meshtown/_probe/{ID} HTTP/1.1\r\nHost: meshtown\r\nConnection: close\r\n\r\n"
    );
    s.write_all(request.as_bytes()).await.unwrap();
    let reply = read_all(&mut s).await;

    // then
    assert!(reply.starts_with("HTTP/1.1 204 "), "reply: {reply}");
    assert!(front.probes().seen(ID));
    assert!(!front.probes().seen(OTHER));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn probe_on_x_meshtown_is_not_noted() {
    // given
    let (front, proxy) = setup().await;

    // when
    let mut s = TcpStream::connect(proxy).await.unwrap();
    let request = format!(
        "GET http://x.meshtown/_probe/{ID} HTTP/1.1\r\nHost: x.meshtown\r\nConnection: close\r\n\r\n"
    );
    s.write_all(request.as_bytes()).await.unwrap();
    let reply = read_all(&mut s).await;

    // then
    assert!(!reply.starts_with("HTTP/1.1 204"), "reply: {reply}");
    assert!(!front.probes().seen(ID));
}
