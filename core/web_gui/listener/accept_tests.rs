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

/// A running accept loop on loopback with an empty router.
struct Running {
    port: u16,
    stop: tokio::sync::watch::Sender<bool>,
    task: tokio::task::JoinHandle<()>,
}

impl Running {
    async fn start() -> Running {
        use super::super::binds::bind_first;
        let (set, port) = bind_first(std::net::Ipv4Addr::LOCALHOST, 0).await.unwrap();
        let auth = AuthState::new("c".to_string(), None, ListenAccess::Localhost);
        let shared = std::sync::Arc::new(WebShared::new(port, String::new(), auth));
        let (stop, stop_rx) = tokio::sync::watch::channel(false);
        let drain = Duration::from_millis(100);
        let router = axum::Router::new();
        let accept = super::accept_loop(set, router, shared, stop_rx, drain);
        let task = crate::node::output::spawn(accept);
        Running { port, stop, task }
    }

    async fn connect(&self) -> tokio::net::TcpStream {
        let loopback = std::net::Ipv4Addr::LOCALHOST;
        tokio::net::TcpStream::connect((loopback, self.port))
            .await
            .unwrap()
    }

    async fn silent(&self, count: usize) -> Vec<tokio::net::TcpStream> {
        let mut held = Vec::new();
        for _ in 0..count {
            held.push(self.connect().await);
        }
        held
    }

    async fn stop(self) {
        self.stop.send(true).unwrap();
        self.task.await.unwrap();
    }
}

/// Sends a request and reads the start of the reply. `false`: the node closed the connection.
async fn answers(stream: &mut tokio::net::TcpStream) -> bool {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let request = b"GET / HTTP/1.1\r\nHost: x\r\n\r\n";
    if stream.write_all(request).await.is_err() {
        return false;
    }
    let mut chunk = [0u8; 12];
    let read = stream.read_exact(&mut chunk);
    let read = tokio::time::timeout(Duration::from_secs(5), read).await;
    read.expect("no reply and no close in time").is_ok()
}

/// The node closes `stream` within five seconds and sends nothing. The head limit closes a silent
/// connection only after 30 seconds.
async fn is_closed(stream: &mut tokio::net::TcpStream) -> bool {
    use tokio::io::AsyncReadExt;
    let mut chunk = [0u8; 1];
    let read = tokio::time::timeout(Duration::from_secs(5), stream.read(&mut chunk)).await;
    matches!(read, Ok(Ok(0) | Err(_)))
}

#[tokio::test]
async fn connections_over_the_limit_are_closed() {
    let page = Running::start().await;
    let mut held = page.silent(64).await;
    let mut over = page.connect().await;
    assert!(is_closed(&mut over).await, "connection 65 stayed open");
    assert!(answers(&mut held[0]).await, "connection 1 got no reply");
    page.stop().await;
}

#[tokio::test]
async fn a_closed_connection_frees_its_place() {
    let page = Running::start().await;
    let mut held = page.silent(64).await;
    // An answered request: the node has taken all 64 connections.
    assert!(answers(&mut held[63]).await);
    drop(held.remove(0));
    let admitted = async {
        while !answers(&mut page.connect().await).await {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    let waited = tokio::time::timeout(Duration::from_secs(5), admitted).await;
    waited.expect("the place stayed taken");
    page.stop().await;
}

#[test]
fn the_address_limit_follows_the_client() {
    use super::super::limits::{Places, PLACES_PER_ADDRESS};
    use crate::web_gui::http::ConnInfo;
    let conn = |last: u8| ConnInfo {
        client_addr: ([192, 168, 1, last], 50000).into(),
        local: ([192, 168, 1, 5], 7777).into(),
    };
    let places = Places::default();
    let held: Vec<_> = (0..PLACES_PER_ADDRESS)
        .map(|_| super::place_for(&places, &conn(20)))
        .collect();
    assert!(held.iter().all(Option::is_some));
    assert!(super::place_for(&places, &conn(20)).is_none());
    assert!(super::place_for(&places, &conn(21)).is_some());
}
