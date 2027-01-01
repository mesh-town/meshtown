use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use crate::shadowsocks::server_test_util::*;
use crate::shadowsocks::test_util::*;
use crate::shadowsocks::*;

const PSK: [u8; KEY_LEN] = [7u8; KEY_LEN];
const PSK_B: [u8; KEY_LEN] = [9u8; KEY_LEN];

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

#[tokio::test]
async fn stale_request_refused() {
    for clock in [NOW + MAX_TIME_DIFF + 1, NOW - MAX_TIME_DIFF - 1] {
        let dir = temp_dir("stale");
        write_keys(&dir, &[("phone", PSK)]);
        let (socks, mut rx) = fake_socks(true).await;
        let server = start_server(&dir, Some(socks), clock).await;
        let mut client = TcpStream::connect(server.addr).await.unwrap();
        client
            .write_all(&request_for(&PSK, 8, b"ping"))
            .await
            .unwrap();
        expect_no_bytes(&mut client).await;
        assert!(
            rx.try_recv().is_err(),
            "the proxy must not see a stale request"
        );
    }
}

#[tokio::test]
async fn refusal_is_reset_not_fin() {
    let (server, _rx, _dir) = setup("reset", true).await;
    let mut client = TcpStream::connect(server.addr).await.unwrap();
    let bytes = request_for(&[8u8; KEY_LEN], 9, b"ping");
    client.write_all(&bytes[..43]).await.unwrap();
    let mut buf = [0u8; 64];
    let read = tokio::time::timeout(Duration::from_secs(5), client.read(&mut buf));
    let err = read
        .await
        .unwrap()
        .expect_err("the server must send RST, not FIN");
    assert_eq!(err.kind(), std::io::ErrorKind::ConnectionReset);
}

#[tokio::test(start_paused = true)]
async fn silent_client_is_cut_after_limit() {
    let (server, _rx, _dir) = setup("silent", true).await;
    let mut client = TcpStream::connect(server.addr).await.unwrap();
    let mut buf = [0u8; 64];
    let wait = Duration::from_secs(15);
    let read = tokio::time::timeout(wait, client.read(&mut buf)).await;
    assert!(matches!(read, Ok(Ok(0)) | Ok(Err(_))), "got {read:?}");
}

#[tokio::test]
async fn sweep_keeps_other_keys() {
    let dir = temp_dir("keeps");
    write_keys(&dir, &[("a", PSK), ("b", PSK_B)]);
    let (socks, _rx) = fake_socks(true).await;
    let server = start_server(&dir, Some(socks), NOW).await;
    let mut a = TcpStream::connect(server.addr).await.unwrap();
    a.write_all(&request_for(&PSK, 10, b"ping")).await.unwrap();
    read_echo(&mut a, &PSK, &[10u8; SALT_LEN], 4).await;
    let mut b = TcpStream::connect(server.addr).await.unwrap();
    b.write_all(&request_for(&PSK_B, 11, b"ping"))
        .await
        .unwrap();
    read_echo(&mut b, &PSK_B, &[11u8; SALT_LEN], 4).await;
    write_keys(&dir, &[("b", PSK_B)]);
    server.shared.sweep();
    expect_no_bytes(&mut a).await;
    let mut buf = [0u8; 64];
    let alive = tokio::time::timeout(Duration::from_millis(300), b.read(&mut buf)).await;
    assert!(alive.is_err(), "the other phone must stay connected");
}

#[tokio::test]
async fn readded_name_drops_old_connection() {
    let (server, _rx, dir) = setup("readd", true).await;
    let mut client = TcpStream::connect(server.addr).await.unwrap();
    client
        .write_all(&request_for(&PSK, 12, b"ping"))
        .await
        .unwrap();
    read_echo(&mut client, &PSK, &[12u8; SALT_LEN], 4).await;
    remove_key(&dir, "phone").unwrap();
    add_key(&dir, "phone").unwrap();
    server.shared.sweep();
    expect_no_bytes(&mut client).await;
}

/// Give the file a fixed time of change, so that only its inode can tell the two files apart.
/// Unix only: on Windows the key ring stamp has no inode.
#[cfg(unix)]
fn pin_time(path: &std::path::Path) {
    let file = std::fs::OpenOptions::new().write(true).open(path).unwrap();
    let time = std::time::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    file.set_modified(time).unwrap();
}

/// Unix only: on Windows the key ring stamp has no inode, so it cannot tell these two files apart.
#[cfg(unix)]
#[test]
fn stamp_changes_on_same_size_rewrite() {
    let dir = temp_dir("stamp");
    let path = dir.join(KEYS_FILE_NAME);
    write_keys(&dir, &[("phone", PSK)]);
    pin_time(&path);
    let ring = crate::shadowsocks::keyring::KeyRing::new(dir.clone());
    let before = ring.stamp();
    let other = dir.join("other.json");
    write_keys(&dir, &[("phone", PSK_B)]);
    std::fs::copy(&path, &other).unwrap();
    pin_time(&other);
    std::fs::rename(&other, &path).unwrap();
    assert_ne!(ring.stamp(), before);
}

#[tokio::test]
async fn member_key_uses_member_login() {
    let (server, mut rx, dir) = setup("member", true).await;
    assert!(set_member(&dir, "phone", true).unwrap());
    let mut client = TcpStream::connect(server.addr).await.unwrap();
    client
        .write_all(&request_for(&PSK, 20, b"ping"))
        .await
        .unwrap();
    read_echo(&mut client, &PSK, &[20u8; SALT_LEN], 4).await;
    assert_eq!(seen(&mut rx).await.login, "outside-member");
}

#[tokio::test]
async fn plain_key_uses_outside_login() {
    let (server, mut rx, dir) = setup("plain", true).await;
    assert!(set_member(&dir, "phone", true).unwrap());
    assert!(set_member(&dir, "phone", false).unwrap());
    let mut client = TcpStream::connect(server.addr).await.unwrap();
    client
        .write_all(&request_for(&PSK, 21, b"ping"))
        .await
        .unwrap();
    read_echo(&mut client, &PSK, &[21u8; SALT_LEN], 4).await;
    assert_eq!(seen(&mut rx).await.login, "outside");
}

#[tokio::test]
async fn member_change_drops_open_connection() {
    let (server, _rx, dir) = setup("member-drop", true).await;
    let mut client = TcpStream::connect(server.addr).await.unwrap();
    client
        .write_all(&request_for(&PSK, 22, b"ping"))
        .await
        .unwrap();
    read_echo(&mut client, &PSK, &[22u8; SALT_LEN], 4).await;
    assert!(set_member(&dir, "phone", true).unwrap());
    server.shared.sweep();
    expect_no_bytes(&mut client).await;
}

#[tokio::test]
async fn member_off_drops_open_connection() {
    let (server, mut rx, dir) = setup("member-off", true).await;
    assert!(set_member(&dir, "phone", true).unwrap());
    let mut client = TcpStream::connect(server.addr).await.unwrap();
    client
        .write_all(&request_for(&PSK, 23, b"ping"))
        .await
        .unwrap();
    read_echo(&mut client, &PSK, &[23u8; SALT_LEN], 4).await;
    assert_eq!(seen(&mut rx).await.login, "outside-member");
    assert!(set_member(&dir, "phone", false).unwrap());
    server.shared.sweep();
    expect_no_bytes(&mut client).await;
}

#[tokio::test]
async fn handshake_over_limit_gets_rst_at_once() {
    let dir = temp_dir("limit");
    write_keys(&dir, &[("phone", PSK)]);
    let server = start_limited(&dir, None, NOW, 2).await;
    let _a = TcpStream::connect(server.addr).await.unwrap();
    let _b = TcpStream::connect(server.addr).await.unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;
    let mut third = TcpStream::connect(server.addr).await.unwrap();
    let mut buf = [0u8; 8];
    let read = tokio::time::timeout(Duration::from_secs(1), third.read(&mut buf)).await;
    let err = read.expect("no answer in 1 s").unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::ConnectionReset);
}

#[tokio::test]
async fn handshake_slot_frees_after_refusal() {
    let dir = temp_dir("free");
    write_keys(&dir, &[("phone", PSK)]);
    let (socks, _rx) = fake_socks(true).await;
    let server = start_limited(&dir, Some(socks), NOW, 1).await;
    let mut bad = TcpStream::connect(server.addr).await.unwrap();
    bad.write_all(&request_for(&[8u8; KEY_LEN], 20, b"ping"))
        .await
        .unwrap();
    expect_no_bytes(&mut bad).await;
    let mut good = TcpStream::connect(server.addr).await.unwrap();
    good.write_all(&request_for(&PSK, 21, b"ping"))
        .await
        .unwrap();
    read_echo(&mut good, &PSK, &[21u8; SALT_LEN], 4).await;
}

#[tokio::test]
async fn open_relay_does_not_hold_a_handshake_slot() {
    let dir = temp_dir("relay");
    write_keys(&dir, &[("phone", PSK)]);
    let (socks, _rx) = fake_socks(true).await;
    let server = start_limited(&dir, Some(socks), NOW, 1).await;
    let mut first = TcpStream::connect(server.addr).await.unwrap();
    first
        .write_all(&request_for(&PSK, 22, b"ping"))
        .await
        .unwrap();
    read_echo(&mut first, &PSK, &[22u8; SALT_LEN], 4).await;
    let mut second = TcpStream::connect(server.addr).await.unwrap();
    second
        .write_all(&request_for(&PSK, 23, b"ping"))
        .await
        .unwrap();
    read_echo(&mut second, &PSK, &[23u8; SALT_LEN], 4).await;
}

#[cfg(unix)]
#[tokio::test]
async fn accepted_phone_socket_has_keepalive() {
    use std::os::fd::BorrowedFd;
    let (server, _rx, _dir) = setup("alive", true).await;
    let client = TcpStream::connect(server.addr).await.unwrap();
    let me = client.local_addr().unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;
    let found = (0..4096).find_map(|raw| {
        // The server runs in this process, so its socket is one of our descriptors.
        let fd = unsafe { BorrowedFd::borrow_raw(raw) };
        let sock = socket2::SockRef::from(&fd);
        let peer = sock.peer_addr().ok()?.as_socket()?;
        (peer == me).then(|| {
            (
                sock.keepalive().unwrap(),
                sock.tcp_keepalive_time().unwrap(),
            )
        })
    });
    assert_eq!(found, Some((true, Duration::from_secs(60))));
}
