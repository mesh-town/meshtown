//! Helpers of the server tests: a key directory, a fake SOCKS5 proxy and a started server.

use std::net::{SocketAddr, TcpListener as StdListener};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{mpsc, watch};

use super::server::{start, Clock, ServerShared};
use super::test_util::{build_request, domain};
use super::*;
use crate::config::config_file::{IfaceFilter, ListenAccess};
use crate::proxy::ProxyFace;

pub const NOW: u64 = 1_700_000_000;

pub fn temp_dir(tag: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("ss-srv-{tag}-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Write the key file with the given names and keys.
pub fn write_keys(dir: &Path, keys: &[(&str, [u8; KEY_LEN])]) {
    let list: Vec<_> = keys
        .iter()
        .map(|(name, psk)| {
            let psk = data_encoding::BASE64.encode(psk);
            serde_json::json!({ "name": name, "psk": psk, "created_at": 1 })
        })
        .collect();
    let json = serde_json::json!({ "version": 1, "keys": list });
    std::fs::write(dir.join(KEYS_FILE_NAME), json.to_string()).unwrap();
}

pub fn face_of(addr: Option<SocketAddr>) -> watch::Receiver<ProxyFace> {
    let face = ProxyFace {
        addr,
        access: ListenAccess::Localhost,
        ifaces: IfaceFilter::Auto,
    };
    watch::channel(face).1
}

/// What the fake proxy saw.
#[derive(Debug, PartialEq, Eq)]
pub struct Seen {
    pub login: String,
    pub target: String,
    pub port: u16,
}

/// A SOCKS5 proxy on the loopback. It accepts or refuses a request and echoes data.
pub async fn fake_socks(accept_request: bool) -> (SocketAddr, mpsc::UnboundedReceiver<Seen>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (tx, rx) = mpsc::unbounded_channel();
    crate::node::output::spawn(async move {
        loop {
            let (stream, _) = listener.accept().await.unwrap();
            crate::node::output::spawn(fake_session(stream, tx.clone(), accept_request));
        }
    });
    (addr, rx)
}

async fn fake_session(mut s: TcpStream, tx: mpsc::UnboundedSender<Seen>, accept_request: bool) {
    let mut hello = [0u8; 3];
    s.read_exact(&mut hello).await.unwrap();
    s.write_all(&[5, 2]).await.unwrap();
    let login = read_login(&mut s).await;
    s.write_all(&[1, 0]).await.unwrap();
    let (target, port) = read_target(&mut s).await;
    let _ = tx.send(Seen {
        login,
        target,
        port,
    });
    let reply = [
        5,
        if accept_request { 0 } else { 5 },
        0,
        1,
        0,
        0,
        0,
        0,
        0,
        0,
    ];
    s.write_all(&reply).await.unwrap();
    if accept_request {
        echo(&mut s).await;
    }
}

async fn echo(s: &mut TcpStream) {
    let mut buf = [0u8; 4096];
    loop {
        match s.read(&mut buf).await {
            Ok(n) if n > 0 => s.write_all(&buf[..n]).await.unwrap(),
            _ => return,
        }
    }
}

async fn read_login(s: &mut TcpStream) -> String {
    let mut head = [0u8; 2];
    s.read_exact(&mut head).await.unwrap();
    let mut name = vec![0u8; usize::from(head[1])];
    s.read_exact(&mut name).await.unwrap();
    let mut password = [0u8; 2];
    s.read_exact(&mut password).await.unwrap();
    String::from_utf8(name).unwrap()
}

async fn read_target(s: &mut TcpStream) -> (String, u16) {
    let mut head = [0u8; 5];
    s.read_exact(&mut head).await.unwrap();
    assert_eq!(head[3], 3, "the test uses domain targets");
    let mut rest = vec![0u8; usize::from(head[4]) + 2];
    s.read_exact(&mut rest).await.unwrap();
    let (name, port) = rest.split_at(rest.len() - 2);
    let name = String::from_utf8(name.to_vec()).unwrap();
    (name, u16::from_be_bytes([port[0], port[1]]))
}

pub struct Running {
    pub addr: SocketAddr,
    pub shared: Arc<ServerShared>,
}

/// Start a server on `127.0.0.1:0`; the clock is fixed.
pub async fn start_server(dir: &Path, socks: Option<SocketAddr>, now: u64) -> Running {
    start_limited(dir, socks, now, 64).await
}

/// Like `start_server` with a given limit of parallel handshakes.
pub async fn start_limited(
    dir: &Path,
    socks: Option<SocketAddr>,
    now: u64,
    limit: usize,
) -> Running {
    start_clocked(dir, socks, Arc::new(move || now), limit)
}

/// Start a server on `127.0.0.1:0` with the given clock and limit of parallel handshakes.
pub fn start_clocked(dir: &Path, socks: Option<SocketAddr>, clock: Clock, limit: usize) -> Running {
    let listener = StdListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let (_task, shared) = start(listener, dir.to_path_buf(), face_of(socks), clock, limit).unwrap();
    Running { addr, shared }
}

/// The request stream of a client: one domain target and `data` as initial payload.
pub fn request_for(psk: &[u8; KEY_LEN], salt: u8, data: &[u8]) -> Vec<u8> {
    let header = encode_request_header(&domain("example.test"), 80, 0, data).unwrap();
    build_request(psk, &[salt; SALT_LEN], NOW, &header)
}

/// Assert that the server closes the connection without a byte.
pub async fn expect_no_bytes(stream: &mut TcpStream) {
    let mut buf = [0u8; 64];
    let read = tokio::time::timeout(Duration::from_secs(5), stream.read(&mut buf)).await;
    match read {
        Ok(Ok(0)) | Ok(Err(_)) => {}
        other => panic!("the server must close without bytes, got {other:?}"),
    }
}
