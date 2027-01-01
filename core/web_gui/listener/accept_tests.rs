//! Tests for `accept.rs`: the signals that wake the address check.

use std::time::Duration;

use crate::config::config_file::{IfaceFilter, ListenAccess};
use crate::web_gui::auth::state::AuthState;
use crate::web_gui::WebShared;

fn shared() -> WebShared {
    let auth = AuthState::new("c".to_string(), None, ListenAccess::Localhost);
    WebShared::new(0, String::new(), auth)
}

async fn woken(shared: &WebShared) -> bool {
    tokio::time::timeout(Duration::from_secs(1), shared.rebind.notified())
        .await
        .is_ok()
}

#[tokio::test]
async fn set_access_wakes_rebind() {
    let shared = shared();
    shared.set_access(ListenAccess::Localnet);
    assert!(woken(&shared).await);
}

#[tokio::test]
async fn set_ifaces_wakes_rebind() {
    let shared = shared();
    shared.set_ifaces(IfaceFilter::Any);
    assert!(woken(&shared).await);
}

#[tokio::test]
async fn rebind_signal_applies_before_tick() {
    use super::super::binds::bind_first;
    let loopback = std::net::Ipv4Addr::LOCALHOST;
    let (mut set, port) = bind_first(loopback, 0).await.unwrap();
    set.apply(&[]).await;
    let auth = AuthState::new("c".to_string(), None, ListenAccess::Localhost);
    let shared = std::sync::Arc::new(WebShared::new(port, String::new(), auth));
    let (stop_tx, stop_rx) = tokio::sync::watch::channel(false);
    let task = crate::node::output::spawn(super::accept_loop(
        set,
        axum::Router::new(),
        shared.clone(),
        stop_rx,
        Duration::from_secs(1),
    ));
    shared.set_access(ListenAccess::Localhost);
    let connect = async {
        while tokio::net::TcpStream::connect((loopback, port))
            .await
            .is_err()
        {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    let accepted = tokio::time::timeout(Duration::from_secs(1), connect).await;
    stop_tx.send(true).unwrap();
    task.await.unwrap();
    assert!(accepted.is_ok(), "the port stayed closed until the tick");
}

/// Sends one proof request on `stream` and reads the reply. An empty text: the node closed the connection.
async fn ask_proof(stream: &mut tokio::net::TcpStream, port: u16, digit: &str) -> String {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let nonce = digit.repeat(64);
    let request =
        format!("GET /api/auth/proof?nonce={nonce} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n");
    if stream.write_all(request.as_bytes()).await.is_err() {
        return String::new();
    }
    let mut reply = Vec::new();
    let mut chunk = [0u8; 1024];
    let whole = |reply: &[u8]| reply.ends_with(b"}");
    while !whole(&reply) {
        match tokio::time::timeout(Duration::from_secs(5), stream.read(&mut chunk)).await {
            Ok(Ok(n @ 1..)) => reply.extend_from_slice(&chunk[..n]),
            Ok(_) => break,
            Err(_) => panic!("no reply in time"),
        }
    }
    String::from_utf8_lossy(&reply).into_owned()
}

/// Waits until the port refuses a new connection.
async fn port_closed(port: u16) {
    let refused = async {
        while tokio::net::TcpStream::connect((std::net::Ipv4Addr::LOCALHOST, port))
            .await
            .is_ok()
        {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    let waited = tokio::time::timeout(Duration::from_secs(5), refused).await;
    waited.expect("the port stayed open");
}

/// Another program can take the port while an old connection is still open.
#[tokio::test(flavor = "multi_thread")]
async fn a_closing_page_gives_no_proof() {
    use super::super::binds::bind_first;
    use crate::web_gui::test_host::{config_with_key, slot_handle, test_app, FakeHost, SnapNode};
    let node = SnapNode::new(Default::default());
    let main = slot_handle("main", node, config_with_key(None));
    let (router, app) = test_app(FakeHost::new(vec![main]));
    let loopback = std::net::Ipv4Addr::LOCALHOST;
    let (set, port) = bind_first(loopback, 0).await.unwrap();
    let (stop_tx, stop_rx) = tokio::sync::watch::channel(false);
    let drain = Duration::from_secs(10);
    let shared = app.shared.clone();
    let task = crate::node::output::spawn(super::accept_loop(set, router, shared, stop_rx, drain));
    let mut old = tokio::net::TcpStream::connect((loopback, port))
        .await
        .unwrap();
    let open = ask_proof(&mut old, port, "1").await;
    assert!(open.starts_with("HTTP/1.1 200"), "{open}");
    stop_tx.send(true).unwrap();
    port_closed(port).await;
    let closing = ask_proof(&mut old, port, "2").await;
    assert!(!closing.contains("\"proof\""), "{closing}");
    let refused = closing.is_empty() || closing.starts_with("HTTP/1.1 503");
    assert!(refused, "{closing}");
    drop(old);
    task.await.unwrap();
}
