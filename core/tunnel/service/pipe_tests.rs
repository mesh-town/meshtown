use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use tokio::io::{duplex, AsyncReadExt, AsyncWriteExt};

use super::{serve_connection, READ_LIMIT};
use crate::tunnel::service::proto::MAX_REQUEST;

/// Counts the calls of the handler and answers `ok`.
fn counting() -> (
    Arc<AtomicUsize>,
    impl FnOnce(u32, String) -> std::future::Ready<String>,
) {
    let calls = Arc::new(AtomicUsize::new(0));
    let seen = calls.clone();
    let handle = move |_pid: u32, _line: String| {
        seen.fetch_add(1, Ordering::SeqCst);
        std::future::ready("ok".to_string())
    };
    (calls, handle)
}

#[tokio::test]
async fn long_line_is_closed_unhandled() {
    let (mut client, server) = duplex(MAX_REQUEST * 2);
    let (calls, handle) = counting();
    client
        .write_all(&vec![b'a'; MAX_REQUEST + 10])
        .await
        .unwrap();
    serve_connection(server, 7, handle).await;
    let mut rest = Vec::new();
    client.read_to_end(&mut rest).await.unwrap();
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    assert!(rest.is_empty());
}

#[tokio::test(start_paused = true)]
async fn silent_client_is_closed_after_5s() {
    let (mut client, server) = duplex(64);
    let (calls, handle) = counting();
    let serving = crate::node::output::spawn(serve_connection(server, 7, handle));
    tokio::time::sleep(READ_LIMIT - Duration::from_millis(1)).await;
    assert!(!serving.is_finished());
    tokio::time::sleep(Duration::from_millis(2)).await;
    serving.await.unwrap();
    let mut rest = Vec::new();
    client.read_to_end(&mut rest).await.unwrap();
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    assert!(rest.is_empty());
}

#[tokio::test]
async fn one_line_gets_one_answer() {
    let (mut client, server) = duplex(1024);
    let pids = Arc::new(std::sync::Mutex::new(Vec::new()));
    let seen = pids.clone();
    let handle = move |pid: u32, line: String| {
        seen.lock().unwrap().push((pid, line));
        std::future::ready("{\"state\":\"off\"}".to_string())
    };
    client.write_all(b"status\n").await.unwrap();
    serve_connection(server, 4242, handle).await;
    let mut answer = String::new();
    client.read_to_string(&mut answer).await.unwrap();
    assert_eq!(answer, "{\"state\":\"off\"}\n");
    assert_eq!(*pids.lock().unwrap(), vec![(4242, "status\n".to_string())]);
}

#[tokio::test(start_paused = true)]
async fn long_line_is_dropped_at_once() {
    let (mut client, server) = duplex(MAX_REQUEST * 2);
    let (calls, handle) = counting();
    client
        .write_all(&vec![b'a'; MAX_REQUEST + 10])
        .await
        .unwrap();
    // The client stays connected and silent: only the limit on the length can end this before `READ_LIMIT`.
    let served =
        tokio::time::timeout(Duration::from_secs(1), serve_connection(server, 7, handle)).await;
    assert!(served.is_ok(), "the long line was not dropped at once");
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    let mut rest = Vec::new();
    client.read_to_end(&mut rest).await.unwrap();
    assert!(rest.is_empty());
}
