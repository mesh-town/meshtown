//! Tests for `binds.rs`: the listener set.

use super::*;

const LOOPBACK: Ipv4Addr = Ipv4Addr::LOCALHOST;

#[tokio::test]
async fn set_of_one_accepts_on_loopback() {
    let (mut set, port) = bind_first(LOOPBACK, 0).await.unwrap();
    let _client = TcpStream::connect((LOOPBACK, port)).await.unwrap();
    let (_stream, peer) = set.recv().await.expect("a connection");
    assert!(peer.ip().is_loopback(), "{peer}");
}

#[tokio::test]
async fn bind_first_busy_port_is_bind_error() {
    let other = TcpListener::bind((LOOPBACK, 0)).await.unwrap();
    let port = other.local_addr().unwrap().port();
    let err = bind_first(LOOPBACK, port).await.err().expect("bind error");
    match err {
        WebStartError::Bind { kind, reason, .. } => {
            assert_eq!(kind, std::io::ErrorKind::AddrInUse);
            assert!(reason.starts_with("on 127.0.0.1:"), "{reason}");
        }
        other => panic!("unexpected error: {other:?}"),
    }
}

#[tokio::test]
async fn close_all_stops_listening() {
    let (mut set, port) = bind_first(LOOPBACK, 0).await.unwrap();
    set.close_all().await;
    assert!(TcpStream::connect((LOOPBACK, port)).await.is_err());
}
