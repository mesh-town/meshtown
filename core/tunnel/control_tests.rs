use tokio_util::sync::CancellationToken;

use super::control::{serve, Control};

fn control(stop: &CancellationToken) -> Control {
    Control::new("tok", stop.clone(), "en0")
}

#[tokio::test]
async fn bad_token_refused() {
    let stop = CancellationToken::new();
    let c = control(&stop);
    for line in ["wrong stop", "stop", "", "tok stop extra", "tokx stop"] {
        let reply = c.answer(line).await;
        assert!(reply.contains("error"), "{line}: {reply}");
    }
    assert!(
        !stop.is_cancelled(),
        "a wrong token must not stop the helper"
    );
}

#[tokio::test]
async fn stop_cancels_token() {
    let stop = CancellationToken::new();
    let reply = control(&stop).answer("tok stop").await;
    assert!(stop.is_cancelled());
    assert!(reply.contains("stopping"), "{reply}");
}

#[tokio::test]
async fn status_reports_iface() {
    let stop = CancellationToken::new();
    let reply = control(&stop).answer("tok status\n").await;
    let v: serde_json::Value = serde_json::from_str(&reply).unwrap();
    assert_eq!(v["state"], "running");
    assert_eq!(v["iface"], "en0");
    assert!(!stop.is_cancelled());
}

#[tokio::test]
async fn channel_answers_over_a_socket() {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    let stop = CancellationToken::new();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server = crate::node::output::spawn(serve(listener, control(&stop)));
    let mut conn = tokio::net::TcpStream::connect(addr).await.unwrap();
    conn.write_all(b"tok stop\n").await.unwrap();
    let mut reply = String::new();
    BufReader::new(conn).read_line(&mut reply).await.unwrap();
    assert!(reply.contains("stopping"), "{reply}");
    server.await.unwrap();
    assert!(stop.is_cancelled());
}

#[tokio::test]
async fn same_length_wrong_token_refused() {
    let stop = CancellationToken::new();
    let c = control(&stop);
    for line in ["tox stop", "TOK stop", "kot stop"] {
        let reply = c.answer(line).await;
        assert!(reply.contains("error"), "{line}: {reply}");
    }
    assert!(
        !stop.is_cancelled(),
        "a token of the same length must not stop the helper"
    );
}
