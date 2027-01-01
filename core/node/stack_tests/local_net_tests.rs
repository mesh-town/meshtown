//! A client of the proxy from the local network may not open an address of this computer. The test socket is on
//! loopback (or on the address of this computer for the local network); `dispatch` gets the address of the client.

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream, UdpSocket};
use tokio::time::timeout;

use super::direct_tests::config;
use super::listen_tests::{lan_ip, STRICT_TURN};
use crate::proxy::front::NetDirectory;
use crate::proxy::open::ClientKind;
use crate::proxy::path::UdpRoute;
use crate::proxy::serve::{dispatch, ProxyConfig};
use crate::proxy::socks5::{
    encode_socks5_request, encode_udp_associate_request, encode_udp_request, Target,
    REP_HOST_UNREACHABLE, REP_OK,
};

const LIMIT: Duration = Duration::from_secs(20);
/// The wait for an answer that must not come.
const SILENCE: Duration = Duration::from_secs(1);
const ATTEMPTS: usize = 30;
const LOCAL_NET: &str = "192.168.1.7:50000";
/// An address outside every network of this computer.
const FOREIGN_NET: &str = "198.51.100.7:50000";
const LOCAL_PROGRAM: &str = "127.0.0.1:50000";
const REASON: &str = "refused: address of this computer";
const NO_NETWORK: &str = "no network for the proxy";

/// An echo server on `ip` that counts its connections.
async fn echo_server(ip: IpAddr) -> (SocketAddr, Arc<AtomicUsize>) {
    let listener = TcpListener::bind((ip, 0)).await.unwrap();
    let addr = listener.local_addr().unwrap();
    let count = Arc::new(AtomicUsize::new(0));
    let seen = count.clone();
    crate::node::output::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            seen.fetch_add(1, Ordering::SeqCst);
            crate::node::output::spawn(async move {
                let (mut read, mut write) = socket.split();
                let _ = tokio::io::copy(&mut read, &mut write).await;
            });
        }
    });
    (addr, count)
}

async fn loopback_server() -> (SocketAddr, Arc<AtomicUsize>) {
    echo_server(Ipv4Addr::LOCALHOST.into()).await
}

/// A connection to a proxy socket on `at`; the proxy takes the client for `from`.
async fn client_on(at: Ipv4Addr, cfg: Option<ProxyConfig>, from: &str) -> TcpStream {
    let listener = TcpListener::bind((at, 0)).await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (client, accepted) = tokio::join!(TcpStream::connect(addr), listener.accept());
    let deadline = tokio::time::Instant::now() + LIMIT;
    let from: SocketAddr = from.parse().unwrap();
    let served = accepted.unwrap().0;
    crate::node::output::spawn(dispatch(
        served,
        cfg,
        NetDirectory::default(),
        from,
        deadline,
    ));
    client.unwrap()
}

/// The SOCKS5 greeting and the request; returns the stream and the reply code.
async fn socks(cfg: Option<ProxyConfig>, from: &str, request: Vec<u8>) -> (TcpStream, u8) {
    let (stream, reply) = socks_reply(cfg, from, request).await;
    (stream, reply[1])
}

/// As `socks`, with the whole reply: it ends with the bound address.
async fn socks_reply(
    cfg: Option<ProxyConfig>,
    from: &str,
    request: Vec<u8>,
) -> (TcpStream, [u8; 10]) {
    let mut stream = client_on(Ipv4Addr::LOCALHOST, cfg, from).await;
    stream.write_all(&[5, 1, 0]).await.unwrap();
    let mut method = [0u8; 2];
    stream.read_exact(&mut method).await.unwrap();
    stream.write_all(&request).await.unwrap();
    let mut reply = [0u8; 10];
    timeout(LIMIT, stream.read_exact(&mut reply))
        .await
        .expect("no reply within the limit")
        .unwrap();
    (stream, reply)
}

fn connect_to(addr: SocketAddr) -> Vec<u8> {
    encode_socks5_request(&Target::Ip(addr.ip()), addr.port()).unwrap()
}

fn connect_head(addr: SocketAddr) -> String {
    format!("CONNECT {addr} HTTP/1.1\r\nHost: {addr}\r\n\r\n")
}

fn get_head(url: &str) -> String {
    format!("GET {url} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n")
}

/// Sends `request` on `stream` and reads the answer to the end of the head.
async fn head_of(stream: &mut TcpStream, request: &str) -> String {
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut head = Vec::new();
    let mut byte = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") {
        match timeout(LIMIT, stream.read(&mut byte)).await {
            Ok(Ok(1)) => head.push(byte[0]),
            _ => break,
        }
    }
    String::from_utf8_lossy(&head).into_owned()
}

/// Sends `request` through the proxy and reads the answer until the proxy closes.
async fn http(cfg: Option<ProxyConfig>, from: &str, request: &str) -> String {
    let mut stream = client_on(Ipv4Addr::LOCALHOST, cfg, from).await;
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut answer = Vec::new();
    let _ = timeout(LIMIT, stream.read_to_end(&mut answer)).await;
    String::from_utf8_lossy(&answer).into_owned()
}

/// Bytes go to the echo server and come back.
async fn echoes(stream: &mut TcpStream) -> bool {
    stream.write_all(b"ping").await.unwrap();
    let mut back = [0u8; 4];
    let read = timeout(LIMIT, stream.read_exact(&mut back)).await;
    matches!(read, Ok(Ok(_))) && &back == b"ping"
}

#[tokio::test]
async fn local_net_client_is_refused_an_address_of_this_computer() {
    let (echo, seen) = loopback_server().await;
    let cfg = config(HashMap::new()).await;

    let (_stream, reply) = socks(Some(cfg), LOCAL_NET, connect_to(echo)).await;

    assert_eq!(reply, REP_HOST_UNREACHABLE);
    assert_eq!(seen.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn local_program_opens_the_same_address() {
    let (echo, _seen) = loopback_server().await;
    let cfg = config(HashMap::new()).await;

    let (mut stream, reply) = socks(Some(cfg), LOCAL_PROGRAM, connect_to(echo)).await;

    assert_eq!(reply, REP_OK);
    assert!(echoes(&mut stream).await);
}

#[tokio::test]
async fn http_requests_from_the_local_net_get_the_reason() {
    let (echo, seen) = loopback_server().await;
    let cfg = config(HashMap::new()).await;

    for request in [connect_head(echo), get_head(&format!("http://{echo}/x"))] {
        let answer = http(Some(cfg.clone()), LOCAL_NET, &request).await;

        assert!(answer.starts_with("HTTP/1.1 502"), "answer: {answer}");
        assert!(answer.contains(REASON), "answer: {answer}");
    }
    assert_eq!(seen.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn name_is_checked_after_the_lookup() {
    let (echo, seen) = loopback_server().await;
    let cfg = config(HashMap::from([("home.example".to_string(), echo)])).await;
    let name = Target::Domain("home.example".to_string());
    let request = encode_socks5_request(&name, echo.port()).unwrap();

    let (_stream, reply) = socks(Some(cfg), LOCAL_NET, request).await;

    assert_eq!(reply, REP_HOST_UNREACHABLE);
    assert_eq!(seen.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn requests_without_a_network_follow_the_same_rule() {
    let _turn = STRICT_TURN.lock().await;
    let (echo, _seen) = loopback_server().await;

    let mut own = 0;
    for _ in 0..ATTEMPTS {
        crate::proxy::set_pac_strict(false);
        own = socks(None, LOCAL_PROGRAM, connect_to(echo)).await.1;
        if own == REP_OK {
            break;
        }
    }
    assert_eq!(own, REP_OK);
    crate::proxy::set_pac_strict(false);
    let other = socks(None, LOCAL_NET, connect_to(echo)).await.1;
    assert_eq!(other, REP_HOST_UNREACHABLE);

    let mut answer = String::new();
    for _ in 0..ATTEMPTS {
        crate::proxy::set_pac_strict(false);
        answer = http(None, LOCAL_NET, &connect_head(echo)).await;
        if !answer.contains(NO_NETWORK) {
            break;
        }
    }
    assert!(answer.starts_with("HTTP/1.1 502"), "answer: {answer}");
    assert!(answer.contains(REASON), "answer: {answer}");
}

#[tokio::test]
async fn mesh_page_still_answers_the_local_net() {
    let cfg = config(HashMap::new()).await;

    let answer = http(Some(cfg), LOCAL_NET, &get_head("http://meshtown/")).await;

    assert!(answer.starts_with("HTTP/1.1 200"), "answer: {answer}");
}

#[tokio::test]
async fn local_net_client_still_gets_a_udp_association() {
    let cfg = config(HashMap::new()).await;

    let (_stream, reply) = socks(Some(cfg), LOCAL_NET, encode_udp_associate_request()).await;

    assert_eq!(reply, REP_OK);
}

#[tokio::test]
async fn local_net_udp_takes_the_route_of_a_usual_client() {
    let cfg = config(HashMap::new()).await;
    let kind = ClientKind::LocalNet { arrived: None };

    let route = crate::proxy::path::open_udp_route_for(&cfg, kind).await;

    assert!(matches!(route, Ok(UdpRoute::Direct)));
}

/// An echo server for datagrams on loopback that counts them.
async fn udp_echo_server() -> (SocketAddr, Arc<AtomicUsize>) {
    let socket = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let addr = socket.local_addr().unwrap();
    let count = Arc::new(AtomicUsize::new(0));
    let seen = count.clone();
    crate::node::output::spawn(async move {
        let mut buf = [0u8; 2048];
        while let Ok((n, from)) = socket.recv_from(&mut buf).await {
            seen.fetch_add(1, Ordering::SeqCst);
            let _ = socket.send_to(&buf[..n], from).await;
        }
    });
    (addr, count)
}

/// Opens an association for the client `from`, sends one datagram to `echo` and waits `limit` for the answer.
/// The control connection stays open until the answer or the end of the wait.
async fn answers_datagram(from: &str, echo: SocketAddr, limit: Duration) -> bool {
    let cfg = config(HashMap::new()).await;
    let (_control, reply) = socks_reply(Some(cfg), from, encode_udp_associate_request()).await;
    assert_eq!(reply[1], REP_OK);
    let bound = SocketAddr::from((
        Ipv4Addr::LOCALHOST,
        u16::from_be_bytes([reply[8], reply[9]]),
    ));
    let client = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let datagram = encode_udp_request(&Target::Ip(echo.ip()), echo.port(), b"ping").unwrap();
    client.send_to(&datagram, bound).await.unwrap();
    let mut buf = [0u8; 2048];
    timeout(limit, client.recv_from(&mut buf)).await.is_ok()
}

#[tokio::test]
async fn udp_from_the_local_net_skips_this_computer() {
    let (echo, seen) = udp_echo_server().await;
    assert!(answers_datagram(LOCAL_PROGRAM, echo, LIMIT).await);
    seen.store(0, Ordering::SeqCst);

    let answered = answers_datagram(LOCAL_NET, echo, SILENCE).await;

    assert!(!answered, "the local network got an answer");
    assert_eq!(seen.load(Ordering::SeqCst), 0);
}

/// The proxy socket is on loopback, so no network of this computer is the network of the client.
#[tokio::test]
async fn own_lan_address_is_closed_without_an_arrival_address() {
    let Some(lan) = lan_ip() else {
        eprintln!("skipped: this computer has no address but loopback");
        return;
    };
    let (echo, seen) = echo_server(lan.into()).await;
    let cfg = config(HashMap::new()).await;

    let answer = http(Some(cfg), FOREIGN_NET, &connect_head(echo)).await;

    assert!(answer.contains(REASON), "answer: {answer}");
    assert_eq!(seen.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn arrival_address_is_open_over_tcp() {
    let Some(lan) = lan_ip() else {
        eprintln!("skipped: this computer has no address but loopback");
        return;
    };
    let (at_lan, _seen) = echo_server(lan.into()).await;
    let (at_loopback, seen) = loopback_server().await;
    let cfg = config(HashMap::new()).await;

    let mut stream = client_on(lan, Some(cfg.clone()), FOREIGN_NET).await;
    let head = head_of(&mut stream, &connect_head(at_lan)).await;
    assert!(head.starts_with("HTTP/1.1 200"), "answer: {head}");
    assert!(echoes(&mut stream).await);

    let mut stream = client_on(lan, Some(cfg), FOREIGN_NET).await;
    let head = head_of(&mut stream, &connect_head(at_loopback)).await;
    assert!(head.starts_with("HTTP/1.1 502"), "answer: {head}");
    assert_eq!(seen.load(Ordering::SeqCst), 0);
}
