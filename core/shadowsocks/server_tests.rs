use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use crate::shadowsocks::server_test_util::*;
use crate::shadowsocks::test_util::*;
use crate::shadowsocks::*;

const PSK: [u8; KEY_LEN] = [7u8; KEY_LEN];

async fn seen(rx: &mut tokio::sync::mpsc::UnboundedReceiver<Seen>) -> Seen {
    let wait = tokio::time::timeout(Duration::from_secs(5), rx.recv());
    wait.await.expect("the proxy saw a request").unwrap()
}

/// Read the response of an echo of `len` bytes and open it.
async fn read_echo(
    stream: &mut TcpStream,
    psk: &[u8; KEY_LEN],
    salt: &[u8; SALT_LEN],
    len: usize,
) -> Vec<u8> {
    let mut bytes = vec![0u8; SALT_LEN + SEALED_FIXED_RESPONSE + len + TAG_LEN];
    let read = tokio::time::timeout(Duration::from_secs(5), stream.read_exact(&mut bytes));
    read.await.unwrap().unwrap();
    open_response(psk, &bytes, salt).unwrap().1
}

async fn setup(
    tag: &str,
    accept_request: bool,
) -> (
    Running,
    tokio::sync::mpsc::UnboundedReceiver<Seen>,
    std::path::PathBuf,
) {
    let dir = temp_dir(tag);
    write_keys(&dir, &[("phone", PSK)]);
    let (socks, rx) = fake_socks(accept_request).await;
    (start_server(&dir, Some(socks), NOW).await, rx, dir)
}

#[tokio::test]
async fn round_trip_through_hop() {
    let (server, mut rx, _dir) = setup("trip", true).await;
    let mut client = TcpStream::connect(server.addr).await.unwrap();
    client
        .write_all(&request_for(&PSK, 1, b"ping"))
        .await
        .unwrap();
    let echo = read_echo(&mut client, &PSK, &[1u8; SALT_LEN], 4).await;
    assert_eq!(echo, b"ping");
    let want = Seen {
        login: "outside".into(),
        target: "example.test".into(),
        port: 80,
    };
    assert_eq!(seen(&mut rx).await, want);
}

#[tokio::test]
async fn wrong_key_gets_no_bytes() {
    let (server, _rx, _dir) = setup("wrong", true).await;
    let mut client = TcpStream::connect(server.addr).await.unwrap();
    client
        .write_all(&request_for(&[8u8; KEY_LEN], 2, b"ping"))
        .await
        .unwrap();
    expect_no_bytes(&mut client).await;
}

#[tokio::test]
async fn short_first_read_gets_no_bytes() {
    let (server, _rx, _dir) = setup("short", true).await;
    let mut client = TcpStream::connect(server.addr).await.unwrap();
    client
        .write_all(&request_for(&PSK, 3, b"ping")[..20])
        .await
        .unwrap();
    expect_no_bytes(&mut client).await;
}

#[tokio::test]
async fn replayed_request_refused() {
    let (server, _rx, _dir) = setup("replay", true).await;
    let bytes = request_for(&PSK, 4, b"ping");
    let mut first = TcpStream::connect(server.addr).await.unwrap();
    first.write_all(&bytes).await.unwrap();
    read_echo(&mut first, &PSK, &[4u8; SALT_LEN], 4).await;
    let mut second = TcpStream::connect(server.addr).await.unwrap();
    second.write_all(&bytes).await.unwrap();
    expect_no_bytes(&mut second).await;
}

#[tokio::test]
async fn revoked_key_drops_open_connection() {
    let (server, _rx, dir) = setup("revoke", true).await;
    let mut client = TcpStream::connect(server.addr).await.unwrap();
    client
        .write_all(&request_for(&PSK, 5, b"ping"))
        .await
        .unwrap();
    read_echo(&mut client, &PSK, &[5u8; SALT_LEN], 4).await;
    remove_key(&dir, "phone").unwrap();
    server.shared.sweep();
    expect_no_bytes(&mut client).await;
}

#[tokio::test]
async fn socks_off_drops_connection() {
    let dir = temp_dir("off");
    write_keys(&dir, &[("phone", PSK)]);
    let server = start_server(&dir, None, NOW).await;
    let mut client = TcpStream::connect(server.addr).await.unwrap();
    client
        .write_all(&request_for(&PSK, 6, b"ping"))
        .await
        .unwrap();
    expect_no_bytes(&mut client).await;
}

#[tokio::test]
async fn socks_refusal_drops_connection() {
    let (server, mut rx, _dir) = setup("refuse", false).await;
    let mut client = TcpStream::connect(server.addr).await.unwrap();
    client
        .write_all(&request_for(&PSK, 7, b"ping"))
        .await
        .unwrap();
    seen(&mut rx).await;
    expect_no_bytes(&mut client).await;
}

#[tokio::test]
async fn fixture_request_reaches_hop() {
    let dir = temp_dir("fixture");
    write_keys(&dir, &[("phone", FIXTURE_PSK)]);
    let (socks, mut rx) = fake_socks(true).await;
    let (_, _, fixed, _) = open_request(&[FIXTURE_PSK], &fixture_request()).unwrap();
    let server = start_server(&dir, Some(socks), fixed.timestamp).await;
    let mut client = TcpStream::connect(server.addr).await.unwrap();
    client.write_all(&fixture_request()).await.unwrap();
    let want = Seen {
        login: "outside".into(),
        target: "localhost".into(),
        port: 18099,
    };
    assert_eq!(seen(&mut rx).await, want);
}
