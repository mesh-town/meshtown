//! Tests of the decision policy for the node's reply: spawn, attach, port in use (`api.rs`).

use super::*;
use crate::web_gui::page_proof::stranger::{Stranger, STRANGER_ANSWERS};
use crate::web_gui::page_proof::test_support::read_past_proof;

#[test]
fn policy_refused_spawns() {
    assert_eq!(start_policy(&Err(ApiError::Refused)), StartDecision::Spawn);
}

#[test]
fn policy_200_attaches() {
    assert_eq!(
        start_policy(&Ok(Reply::Ok(serde_json::json!({})))),
        StartDecision::Attach
    );
}

#[test]
fn policy_everything_else_is_port_busy() {
    let busy = [
        Ok(Reply::Unauthorized),
        Ok(Reply::Accepted),
        Ok(Reply::Stopping),
        Ok(Reply::OtherStatus(404)),
        Err(ApiError::Timeout),
        Err(ApiError::NotHttp("SSH".to_string())),
    ];
    for reply in &busy {
        assert_eq!(
            start_policy(reply),
            StartDecision::PortBusy,
            "{}",
            reply_summary(reply)
        );
    }
}

#[test]
fn not_proven_is_port_busy() {
    let reply = Err(ApiError::NotProven);
    assert_eq!(start_policy(&reply), StartDecision::PortBusy);
    assert_eq!(
        reply_summary(&reply),
        "the page did not prove that it knows the token"
    );
}

#[test]
fn other_node_is_neither_attached_nor_replaced() {
    let reply = Err(ApiError::OtherNode);
    assert_eq!(start_policy(&reply), StartDecision::OtherNode);
}

fn token_file(name: &str, token: &str) -> std::path::PathBuf {
    let dir = crate::tray::app::local_api::tests::temp_dir(name);
    let path = dir.join("web-token");
    std::fs::write(&path, token).unwrap();
    path
}

#[tokio::test(flavor = "multi_thread")]
async fn not_proven_reads_the_token_again_once() {
    let path = token_file("proof-never", "OLD");
    let stranger = Stranger::start(STRANGER_ANSWERS[1]);
    let reply = fetch_reply(stranger.port, &path, NodeRequest::State, None).await;
    assert!(matches!(reply, Err(ApiError::NotProven)), "{reply:?}");
    assert_eq!(stranger.connections(), 2);
}

/// The first connection changes the token file and refuses; the node then proves the new token.
#[tokio::test(flavor = "multi_thread")]
async fn a_changed_token_is_proven_at_the_second_try() {
    let path = token_file("proof-rotated", "OLD");
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let file = path.clone();
    let server = crate::node::output::spawn(async move {
        let (first, _) = listener.accept().await.unwrap();
        std::fs::write(&file, "NEW").unwrap();
        drop_with(first, b"HTTP/1.1 401 No\r\nContent-Length: 0\r\n\r\n").await;
        let (mut second, _) = listener.accept().await.unwrap();
        let request = read_past_proof(&mut second, "NEW").await;
        drop_with(second, b"HTTP/1.0 200 OK\r\n\r\n{}").await;
        String::from_utf8_lossy(&request).into_owned()
    });
    let reply = fetch_reply(port, &path, NodeRequest::State, None).await;
    assert!(matches!(reply, Ok(Reply::Ok(_))), "{reply:?}");
    let request = server.await.unwrap();
    assert!(request.contains("X-Meshtown-Token: NEW"), "{request}");
}

async fn drop_with(mut stream: tokio::net::TcpStream, reply: &[u8]) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let mut buf = [0u8; 2048];
    let _ = tokio::time::timeout(Duration::from_millis(200), stream.read(&mut buf)).await;
    let _ = stream.write_all(reply).await;
    let _ = stream.shutdown().await;
}
