//! Tests for `binds.rs`: the listener set.

use std::collections::VecDeque;
use std::io::ErrorKind;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::net::TcpStream;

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

/// What one call of `Scripted` gives. An empty script gives nothing more.
enum Step {
    Fail(ErrorKind, &'static str),
    Give(Accepted),
}

/// A source that follows a script and counts the calls.
struct Scripted {
    steps: Mutex<VecDeque<Step>>,
    calls: Arc<AtomicUsize>,
    /// Fail with this text after the script ends.
    then_fail: Option<&'static str>,
}

impl Source for Scripted {
    async fn accept(&self) -> std::io::Result<Accepted> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        tokio::task::yield_now().await;
        let step = self.steps.lock().unwrap().pop_front();
        let after = self.then_fail.map(|why| Step::Fail(ErrorKind::Other, why));
        match step.or(after) {
            Some(Step::Give(accepted)) => Ok(accepted),
            Some(Step::Fail(kind, why)) => Err(std::io::Error::new(kind, why)),
            None => std::future::pending().await,
        }
    }
}

/// The number of journal lines of the page that contain `marker`.
fn lines_with(marker: &str) -> usize {
    let lines = crate::node::output::log_page(0, 100_000).lines;
    lines
        .iter()
        .filter(|l| l.tag == "web" && l.text.contains(marker))
        .count()
}

async fn settle() {
    for _ in 0..50 {
        tokio::task::yield_now().await;
    }
}

#[tokio::test(start_paused = true)]
async fn accept_error_waits_before_the_next_try() {
    let calls = Arc::new(AtomicUsize::new(0));
    let source = Scripted {
        steps: Mutex::default(),
        calls: calls.clone(),
        then_fail: Some("no free descriptors (wait test)"),
    };
    let (tx, _rx) = mpsc::channel(1);
    let task = crate::node::output::spawn(accept_task(source, tx));
    settle().await;
    assert_eq!(calls.load(Ordering::SeqCst), 1, "no pause after the error");
    tokio::time::advance(Duration::from_millis(990)).await;
    settle().await;
    assert_eq!(calls.load(Ordering::SeqCst), 1, "the pause is too short");
    tokio::time::advance(Duration::from_millis(20)).await;
    settle().await;
    assert_eq!(calls.load(Ordering::SeqCst), 2, "no new try after 1 s");
    assert_eq!(lines_with("(wait test)"), 1);
    task.abort();
}

#[tokio::test(start_paused = true)]
async fn accept_works_after_an_error() {
    let listener = TcpListener::bind((LOOPBACK, 0)).await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (client, server) = tokio::join!(TcpStream::connect(addr), listener.accept());
    let client = client.unwrap();
    let from = client.local_addr().unwrap();
    let steps = [
        Step::Fail(ErrorKind::Other, "first failure (after test)"),
        Step::Give(server.unwrap()),
        Step::Fail(ErrorKind::Other, "second failure (after test)"),
    ];
    let source = Scripted {
        steps: Mutex::new(steps.into()),
        calls: Arc::default(),
        then_fail: None,
    };
    let (tx, mut rx) = mpsc::channel(1);
    let task = crate::node::output::spawn(accept_task(source, tx));
    let (_stream, peer) = rx.recv().await.expect("a connection after the error");
    assert_eq!(peer, from);
    tokio::time::sleep(Duration::from_secs(5)).await;
    assert_eq!(lines_with("(after test)"), 2);
    task.abort();
}

#[tokio::test(start_paused = true)]
async fn an_error_of_one_connection_does_not_pause() {
    let listener = TcpListener::bind((LOOPBACK, 0)).await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (client, server) = tokio::join!(TcpStream::connect(addr), listener.accept());
    let from = client.unwrap().local_addr().unwrap();
    let steps = [
        Step::Fail(ErrorKind::ConnectionAborted, "aborted (connection test)"),
        Step::Fail(ErrorKind::ConnectionReset, "reset (connection test)"),
        Step::Fail(ErrorKind::ConnectionRefused, "refused (connection test)"),
        Step::Give(server.unwrap()),
    ];
    let source = Scripted {
        steps: Mutex::new(steps.into()),
        calls: Arc::default(),
        then_fail: None,
    };
    let (tx, mut rx) = mpsc::channel(1);
    let start = tokio::time::Instant::now();
    let task = crate::node::output::spawn(accept_task(source, tx));
    let (_stream, peer) = rx.recv().await.expect("a connection after the errors");
    assert_eq!(peer, from);
    assert_eq!(start.elapsed(), Duration::ZERO);
    assert_eq!(lines_with("(connection test)"), 1);
    task.abort();
}

/// How many errors `Eager` gives.
const EAGER_ERRORS: usize = 1000;

/// A source that gives its connection errors without a wait, so it never yields by itself.
struct Eager(Arc<AtomicUsize>);

impl Source for Eager {
    async fn accept(&self) -> std::io::Result<Accepted> {
        if self.0.fetch_add(1, Ordering::SeqCst) >= EAGER_ERRORS {
            return std::future::pending().await;
        }
        Err(ErrorKind::ConnectionAborted.into())
    }
}

#[tokio::test]
async fn errors_of_connections_let_other_tasks_run() {
    let calls = Arc::new(AtomicUsize::new(0));
    let (tx, _rx) = mpsc::channel(1);
    let task = crate::node::output::spawn(accept_task(Eager(calls.clone()), tx));
    tokio::task::yield_now().await;
    let seen = calls.load(Ordering::SeqCst);
    assert!(seen < EAGER_ERRORS, "the accept task did not yield");
    task.abort();
}
