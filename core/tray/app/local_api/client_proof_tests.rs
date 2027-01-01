use super::*;
use crate::tray::app::local_api::tests::FAKE_TOKEN;
use crate::web_gui::page_proof::stranger::{Stranger, STRANGER_ANSWERS};

#[tokio::test(flavor = "multi_thread")]
async fn tray_sends_no_token_to_a_stranger() {
    for answer in STRANGER_ANSWERS {
        let stranger = Stranger::start(answer);
        let port = stranger.port;
        let replies = [
            get_state(port, FAKE_TOKEN).await,
            get_overview(port, FAKE_TOKEN).await,
            get_latest_release(port, FAKE_TOKEN).await,
            post_stop(port, FAKE_TOKEN).await,
            get_config(port, FAKE_TOKEN, None).await,
            post_invite(port, FAKE_TOKEN, None).await,
            put_config(port, FAKE_TOKEN, None, b"{}").await,
        ];
        for reply in replies {
            assert!(
                matches!(reply, Err(ApiError::NotProven)),
                "{answer}: {reply:?}"
            );
        }
        assert_eq!(stranger.connections(), 7, "{answer}");
        assert!(!stranger.saw(FAKE_TOKEN), "{answer}");
    }
}

/// The time limit of the exchange also covers the proof.
#[tokio::test(flavor = "multi_thread")]
async fn a_silent_proof_ends_at_the_exchange_limit() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let limit = std::time::Duration::from_secs(8);
    let reply = tokio::time::timeout(limit, get_state(port, FAKE_TOKEN)).await;
    assert!(matches!(reply, Ok(Err(ApiError::Timeout))), "{reply:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn tray_without_a_token_asks_for_no_proof() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = crate::node::output::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let mut buf = [0u8; 2048];
        let n = stream.read(&mut buf).await.unwrap();
        let _ = stream.write_all(b"HTTP/1.0 200 OK\r\n\r\n{}").await;
        String::from_utf8_lossy(&buf[..n]).into_owned()
    });
    let reply = get_state(port, "").await;
    let request = server.await.unwrap();
    assert!(request.starts_with("GET /api/state "), "{request}");
    assert!(!request.contains("X-Meshtown-Token"), "{request}");
    assert!(matches!(reply, Ok(Reply::Ok(_))), "{reply:?}");
}
