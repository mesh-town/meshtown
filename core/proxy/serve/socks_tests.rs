//! Tests for the route mark of a SOCKS5 login (`socks.rs`): the login `direct` bypasses the route choice.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::timeout;

use super::*;
use crate::exit::PeerConnPool;
use crate::proxy::open::ClientKind;
use crate::proxy::route::RouteCtx;
use crate::site_checks::doh::Resolver;
use crate::site_checks::http_min::HttpLimits;

const WAIT: Duration = Duration::from_secs(5);
const CMD_CONNECT: u8 = 1;
const CMD_UDP: u8 = 3;

/// A config whose route refuses: the only chosen exit is the node itself, so no candidate is left.
async fn refusing_config() -> ProxyConfig {
    config_with_strict(true).await
}

/// Like `refusing_config`, with the strictness set explicitly.
async fn config_with_strict(strict: bool) -> ProxyConfig {
    let key = crate::members::network_key::NetworkKey::generate().unwrap();
    let node = crate::node::start_node(crate::node::NodeConfig::for_loopback_test(key))
        .await
        .unwrap();
    let resolver = Resolver::new(
        SocketAddr::from(([127, 0, 0, 1], 1)),
        HttpLimits::default(),
        "meshtown-test".to_string(),
    )
    .expect("resolver with a stub address");
    ProxyConfig {
        direct_iface: Default::default(),
        internal: Default::default(),
        route: RouteCtx::new(
            node.members.clone(),
            node.domains.clone(),
            node.id,
            vec![node.id],
        )
        .with_strict(Arc::new(move || strict)),
        stack: node.stack.clone(),
        pool: PeerConnPool::default(),
        resolver: Arc::new(resolver),
        host_overrides: Arc::new(HashMap::new()),
        udp_slots: crate::proxy::udp_slots(),
    }
}

/// Serves one accepted connection with `cfg`; returns the client's end.
async fn client_of(cfg: ProxyConfig) -> TcpStream {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let client = TcpStream::connect(listener.local_addr().unwrap())
        .await
        .unwrap();
    let (accepted, _) = listener.accept().await.unwrap();
    let deadline = tokio::time::Instant::now() + WAIT;
    crate::node::output::spawn(serve_socks5_connection(
        accepted,
        Some(cfg),
        NetDirectory::default(),
        deadline,
        ClientKind::Usual,
    ));
    client
}

/// The greeting (with the login `direct` or without any), then the request; returns the reply code.
async fn ask(client: &mut TcpStream, direct: bool, command: u8, target: ([u8; 4], u16)) -> u8 {
    if direct {
        let mut hello = vec![5, 2, 0, 2, 1, 6];
        hello.extend_from_slice(b"direct");
        hello.extend_from_slice(&[1, b'x']);
        client.write_all(&hello).await.unwrap();
        let mut answer = [0u8; 4];
        client.read_exact(&mut answer).await.unwrap();
        assert_eq!(answer, [5, 2, 1, 0]);
    } else {
        client.write_all(&[5, 1, 0]).await.unwrap();
        let mut answer = [0u8; 2];
        client.read_exact(&mut answer).await.unwrap();
        assert_eq!(answer, [5, 0]);
    }
    let mut request = vec![5, command, 0, 1];
    request.extend_from_slice(&target.0);
    request.extend_from_slice(&target.1.to_be_bytes());
    client.write_all(&request).await.unwrap();
    let mut reply = [0u8; 10];
    timeout(WAIT, client.read_exact(&mut reply))
        .await
        .expect("a reply in time")
        .unwrap();
    reply[1]
}

#[tokio::test]
async fn direct_login_bypasses_route_choice() {
    // given: a route that refuses and a local listener
    let target = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = target.local_addr().unwrap().port();
    // when: the client with the login `direct` connects to it
    let mut a = client_of(refusing_config().await).await;
    let code = ask(&mut a, true, CMD_CONNECT, ([127, 0, 0, 1], port)).await;
    // then: the node opened it itself and the bytes reach the listener
    assert_eq!(code, socks5::REP_OK);
    let (mut seen, _) = timeout(WAIT, target.accept()).await.unwrap().unwrap();
    a.write_all(b"ping").await.unwrap();
    let mut got = [0u8; 4];
    timeout(WAIT, seen.read_exact(&mut got))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(&got, b"ping");

    // when: the same request without the login
    let mut b = client_of(refusing_config().await).await;
    let code = ask(&mut b, false, CMD_CONNECT, ([127, 0, 0, 1], port)).await;
    // then: it follows the route, which refuses
    assert_ne!(code, socks5::REP_OK);
}

#[tokio::test]
async fn direct_login_udp_associate_goes_direct() {
    // given: a route that refuses
    let mut client = client_of(refusing_config().await).await;
    // when: UDP ASSOCIATE with the login `direct`
    let code = ask(&mut client, true, CMD_UDP, ([0, 0, 0, 0], 0)).await;
    // then: the association is open without a route choice
    assert_eq!(code, socks5::REP_OK);

    // when: the same without the login
    let mut plain = client_of(refusing_config().await).await;
    let code = ask(&mut plain, false, CMD_UDP, ([0, 0, 0, 0], 0)).await;
    // then: the route refuses
    assert_ne!(code, socks5::REP_OK);
}

#[tokio::test]
async fn direct_login_reaches_gateway_without_exits() {
    // given: a route that refuses
    let mut client = client_of(refusing_config().await).await;
    // when: CONNECT to the UDP gateway target with the login `direct`
    let code = ask(&mut client, true, CMD_CONNECT, ([240, 0, 0, 1], 7300)).await;
    // then: the node answers as the gateway itself
    assert_eq!(code, socks5::REP_OK);
}

#[tokio::test]
async fn non_strict_offline_exits_connect_directly() {
    // given: no chosen exit is online, the mode is not strict, and a local listener
    let target = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = target.local_addr().unwrap().port();
    // when: a client without the login `direct` connects to it
    let mut client = client_of(config_with_strict(false).await).await;
    let code = ask(&mut client, false, CMD_CONNECT, ([127, 0, 0, 1], port)).await;
    // then: the node opened it itself and the bytes reach the listener
    assert_eq!(code, socks5::REP_OK);
    let (mut seen, _) = timeout(WAIT, target.accept()).await.unwrap().unwrap();
    client.write_all(b"ping").await.unwrap();
    let mut got = [0u8; 4];
    timeout(WAIT, seen.read_exact(&mut got))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(&got, b"ping");
}
