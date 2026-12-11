//! Tests for the SOCKS5 server of the hold tunnel (`direct.rs`).

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream, UdpSocket};
use tokio::time::timeout;

use super::*;
use crate::site_checks::http_min::HttpLimits;

const WAIT: Duration = Duration::from_secs(5);
const CMD_CONNECT: u8 = 1;
const CMD_UDP: u8 = 3;

fn stub_resolver() -> Arc<Resolver> {
    let stub = SocketAddr::from(([127, 0, 0, 1], 1));
    let resolver = Resolver::new(stub, HttpLimits::default(), "meshtown-test".to_string());
    Arc::new(resolver.expect("resolver with a stub address"))
}

/// A server of the module on the loopback with the given host overrides; returns its address.
async fn server_with(overrides: HashMap<String, SocketAddr>) -> (SocketAddr, CancellationToken) {
    let config = local_exit_config(
        stub_resolver(),
        Arc::new(overrides),
        OutIface::default(),
        crate::exit::InternalNet::default(),
    );
    server_on(config).await
}

/// A server of the module on the loopback with a ready config; returns its address.
async fn server_on(config: ExitConfig) -> (SocketAddr, CancellationToken) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let stop = CancellationToken::new();
    crate::node::output::spawn(serve(listener, config, stop.clone()));
    (addr, stop)
}

/// The greeting with the login (`None` - without any), then the request; returns the stream and the reply code.
async fn ask(server: SocketAddr, login: Option<&str>, command: u8, tail: &[u8]) -> (TcpStream, u8) {
    let mut client = TcpStream::connect(server).await.unwrap();
    match login {
        Some(name) => {
            let mut hello = vec![5, 1, 2, 1, name.len() as u8];
            hello.extend_from_slice(name.as_bytes());
            hello.extend_from_slice(&[1, b'x']);
            client.write_all(&hello).await.unwrap();
            let mut answer = [0u8; 4];
            client.read_exact(&mut answer).await.unwrap();
        }
        None => {
            client.write_all(&[5, 1, 0]).await.unwrap();
            let mut answer = [0u8; 2];
            client.read_exact(&mut answer).await.unwrap();
        }
    }
    let mut request = vec![5, command, 0];
    request.extend_from_slice(tail);
    client.write_all(&request).await.unwrap();
    let mut reply = [0u8; 10];
    timeout(WAIT, client.read_exact(&mut reply))
        .await
        .expect("a reply in time")
        .unwrap();
    (client, reply[1])
}

fn ipv4_tail(addr: SocketAddr) -> Vec<u8> {
    let SocketAddr::V4(v4) = addr else {
        panic!("ipv4 only")
    };
    let mut tail = vec![1];
    tail.extend_from_slice(&v4.ip().octets());
    tail.extend_from_slice(&v4.port().to_be_bytes());
    tail
}

fn domain_tail(name: &str, port: u16) -> Vec<u8> {
    let mut tail = vec![3, name.len() as u8];
    tail.extend_from_slice(name.as_bytes());
    tail.extend_from_slice(&port.to_be_bytes());
    tail
}

async fn echo_listener() -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    crate::node::output::spawn(async move {
        while let Ok((mut s, _)) = listener.accept().await {
            crate::node::output::spawn(async move {
                let mut buf = [0u8; 64];
                while let Ok(n) = s.read(&mut buf).await {
                    if n == 0 || s.write_all(&buf[..n]).await.is_err() {
                        return;
                    }
                }
            });
        }
    });
    addr
}

async fn assert_echo(client: &mut TcpStream) {
    client.write_all(b"ping").await.unwrap();
    let mut got = [0u8; 4];
    timeout(WAIT, client.read_exact(&mut got))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(&got, b"ping");
}

#[tokio::test]
async fn refuses_without_direct_login() {
    // given: a target that must not be touched
    let target = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let tail = ipv4_tail(target.local_addr().unwrap());
    let (server, _stop) = server_with(HashMap::new()).await;
    // when: no login, then the login `x`
    for login in [None, Some("x")] {
        let (_client, code) = ask(server, login, CMD_CONNECT, &tail).await;
        // then: refused by the rules
        assert_eq!(code, REP_NOT_ALLOWED);
    }
    // and the target saw no connection
    assert!(timeout(Duration::from_millis(300), target.accept())
        .await
        .is_err());
}

#[tokio::test]
async fn direct_connect_reaches_target() {
    let tail = ipv4_tail(echo_listener().await);
    let (server, _stop) = server_with(HashMap::new()).await;
    let (mut client, code) = ask(server, Some("direct"), CMD_CONNECT, &tail).await;
    assert_eq!(code, socks5::REP_OK);
    assert_echo(&mut client).await;
}

#[tokio::test]
async fn domain_goes_through_overrides() {
    let target = echo_listener().await;
    let overrides = HashMap::from([("example.test".to_string(), target)]);
    let (server, _stop) = server_with(overrides).await;
    let tail = domain_tail("example.test", 80);
    let (mut client, code) = ask(server, Some("direct"), CMD_CONNECT, &tail).await;
    assert_eq!(code, socks5::REP_OK);
    assert_echo(&mut client).await;
}

#[tokio::test]
async fn gateway_target_served_as_udpgw() {
    // given: a UDP echo
    let echo = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let echo_addr = echo.local_addr().unwrap();
    crate::node::output::spawn(async move {
        let mut buf = [0u8; 256];
        while let Ok((n, from)) = echo.recv_from(&mut buf).await {
            let _ = echo.send_to(&buf[..n], from).await;
        }
    });
    // (the gateway refuses a loopback address given as a literal, so the echo is named through the overrides)
    let overrides = HashMap::from([("echo.test".to_string(), echo_addr)]);
    let (server, _stop) = server_with(overrides).await;
    // when: CONNECT to the gateway target and one data frame (flags DATA, conn id 1, domain target)
    let tail = ipv4_tail(SocketAddr::from(([240, 0, 0, 1], 7300)));
    let (mut client, code) = ask(server, Some("direct"), CMD_CONNECT, &tail).await;
    assert_eq!(code, socks5::REP_OK);
    let mut body = vec![0x02, 0, 1, 3, 9];
    body.extend_from_slice(b"echo.test");
    body.extend_from_slice(&echo_addr.port().to_be_bytes());
    body.extend_from_slice(b"udp-ping");
    let mut frame = (body.len() as u16).to_be_bytes().to_vec();
    frame.extend_from_slice(&body);
    client.write_all(&frame).await.unwrap();
    // then: the echo comes back in a frame
    let mut len = [0u8; 2];
    timeout(WAIT, client.read_exact(&mut len))
        .await
        .unwrap()
        .unwrap();
    let mut reply = vec![0u8; usize::from(u16::from_be_bytes(len))];
    client.read_exact(&mut reply).await.unwrap();
    assert!(reply.ends_with(b"udp-ping"));
}

#[tokio::test]
async fn closed_port_gets_failure_reply() {
    let closed = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let tail = ipv4_tail(closed.local_addr().unwrap());
    drop(closed);
    let (server, _stop) = server_with(HashMap::new()).await;
    let (_client, code) = ask(server, Some("direct"), CMD_CONNECT, &tail).await;
    assert_eq!(code, socks5::REP_HOST_UNREACHABLE);
}

#[tokio::test]
async fn udp_associate_not_supported() {
    let (server, _stop) = server_with(HashMap::new()).await;
    let tail = ipv4_tail(SocketAddr::from(([0, 0, 0, 0], 0)));
    let (_client, code) = ask(server, Some("direct"), CMD_UDP, &tail).await;
    assert_eq!(code, socks5::REP_CMD_NOT_SUPPORTED);
}

#[tokio::test]
async fn resolver_bound_to_iface() {
    let config = exit_config("en0").unwrap();
    assert_eq!(config.resolver.bound_name().as_deref(), Some("en0"));
}

#[tokio::test]
async fn connect_bound_to_config_iface() {
    // given: the config of the service bound to an interface that does not exist
    let target = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let tail = ipv4_tail(target.local_addr().unwrap());
    let config = exit_config("nosuch0").expect("config for a missing interface");
    let (server, _stop) = server_on(config).await;
    // when: a direct CONNECT to the loopback target
    let (_client, code) = ask(server, Some("direct"), CMD_CONNECT, &tail).await;
    // then: the connection is not opened past the interface
    assert_eq!(code, socks5::REP_HOST_UNREACHABLE);
    assert!(timeout(Duration::from_millis(300), target.accept())
        .await
        .is_err());
}
