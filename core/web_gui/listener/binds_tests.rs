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

#[tokio::test]
async fn apply_empty_closes_loopback() {
    let (mut set, port) = bind_first(LOOPBACK, 0).await.unwrap();
    let events = set.apply(&[]).await;
    assert_eq!(events, vec![BindEvent::Closed(LOOPBACK)]);
    assert!(TcpStream::connect((LOOPBACK, port)).await.is_err());
}

#[tokio::test]
async fn apply_reopens_on_same_port() {
    let (mut set, port) = bind_first(LOOPBACK, 0).await.unwrap();
    set.apply(&[]).await;
    let events = set.apply(&[LOOPBACK]).await;
    assert_eq!(events, vec![BindEvent::Opened(LOOPBACK)]);
    let _client = TcpStream::connect((LOOPBACK, port)).await.unwrap();
    assert!(set.recv().await.is_some());
}

#[tokio::test]
async fn apply_same_set_no_events() {
    let (mut set, _) = bind_first(LOOPBACK, 0).await.unwrap();
    assert!(set.apply(&[LOOPBACK]).await.is_empty());
    assert!(set.apply(&[LOOPBACK]).await.is_empty());
}

#[tokio::test]
async fn apply_bind_error_logged_once() {
    let (mut set, _) = bind_first(LOOPBACK, 0).await.unwrap();
    let bad = Ipv4Addr::new(192, 0, 2, 1);
    let is_failed =
        |e: &Vec<BindEvent>| matches!(e.as_slice(), [BindEvent::Failed(ip, _)] if *ip == bad);
    assert!(is_failed(&set.apply(&[LOOPBACK, bad]).await));
    assert!(set.apply(&[LOOPBACK, bad]).await.is_empty());
    set.apply(&[LOOPBACK]).await;
    assert!(is_failed(&set.apply(&[LOOPBACK, bad]).await));
}

#[test]
fn event_lines_exact() {
    let ip = Ipv4Addr::new(192, 168, 1, 5);
    let line = |e| event_line(&e, 7777);
    assert_eq!(
        line(BindEvent::Opened(ip)),
        "page: also open at http://192.168.1.5:7777"
    );
    assert_eq!(
        line(BindEvent::Closed(ip)),
        "page: closed at 192.168.1.5 (the address is gone)"
    );
    assert_eq!(
        line(BindEvent::Failed(ip, "boom".into())),
        "page: can't open at 192.168.1.5 (boom)"
    );
}

#[tokio::test]
async fn open_addrs_skips_loopback() {
    let (set, _) = bind_first(LOOPBACK, 0).await.unwrap();
    assert!(set.open_addrs().is_empty());
}
