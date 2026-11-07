use tokio_util::sync::CancellationToken;

use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

use super::control::{mac_matches, reply_mac, request_mac, serve, Control};

fn control(stop: &CancellationToken) -> Control {
    Control::new("tok", stop.clone(), "en0")
}

#[tokio::test]
async fn stop_cancels_token() {
    let stop = CancellationToken::new();
    let reply = control(&stop).answer("stop").await;
    assert!(stop.is_cancelled());
    assert!(reply.contains("stopping"), "{reply}");
}

#[tokio::test]
async fn status_reports_iface() {
    let stop = CancellationToken::new();
    let reply = control(&stop).answer("status").await;
    let v: serde_json::Value = serde_json::from_str(&reply).unwrap();
    assert_eq!(v["state"], "running");
    assert_eq!(v["iface"], "en0");
    assert!(!stop.is_cancelled());
}

#[tokio::test]
async fn unknown_command_is_an_error() {
    let stop = CancellationToken::new();
    let reply = control(&stop).answer("reboot").await;
    assert!(reply.contains("error"), "{reply}");
    assert!(!stop.is_cancelled());
}

/// A connection to a live channel: the helper's nonce is read, the rest is up to the test.
async fn connect(addr: std::net::SocketAddr) -> (BufReader<tokio::net::TcpStream>, String) {
    let mut conn = BufReader::new(tokio::net::TcpStream::connect(addr).await.unwrap());
    let mut nonce_h = String::new();
    conn.read_line(&mut nonce_h).await.unwrap();
    (conn, nonce_h.trim().to_string())
}

async fn live(stop: &CancellationToken) -> std::net::SocketAddr {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    crate::node::output::spawn(serve(listener, control(stop)));
    addr
}

fn request(token: &str, nonce_h: &str, cmd: &str) -> String {
    let nonce_c = "aa".repeat(16);
    format!(
        "{} {nonce_c} {cmd}\n",
        request_mac(token, nonce_h, &nonce_c, cmd)
    )
}

/// What the helper sends after the request; `None` if it closed without a word.
async fn read_answer(conn: &mut BufReader<tokio::net::TcpStream>) -> Option<String> {
    let mut reply = String::new();
    let n = conn.read_line(&mut reply).await.unwrap_or(0);
    (n > 0).then_some(reply)
}

#[tokio::test]
async fn channel_answers_over_a_socket() {
    let stop = CancellationToken::new();
    let addr = live(&stop).await;
    let (mut conn, nonce_h) = connect(addr).await;
    conn.write_all(request("tok", &nonce_h, "stop").as_bytes())
        .await
        .unwrap();
    let reply = read_answer(&mut conn).await.unwrap();
    let (json, mac) = reply.trim_end().rsplit_once(' ').unwrap();
    assert!(json.contains("stopping"), "{reply}");
    assert!(mac_matches(
        mac,
        reply_mac("tok", &"aa".repeat(16), "stop", json)
    ));
    assert!(stop.is_cancelled());
}

#[tokio::test]
async fn helper_rejects_wrong_mac() {
    let stop = CancellationToken::new();
    let addr = live(&stop).await;
    let (mut conn, nonce_h) = connect(addr).await;
    conn.write_all(request("wrong", &nonce_h, "stop").as_bytes())
        .await
        .unwrap();
    assert_eq!(read_answer(&mut conn).await, None);
    let (mut conn, _) = connect(addr).await;
    conn.write_all(b"tok stop\n").await.unwrap();
    assert_eq!(read_answer(&mut conn).await, None);
    assert!(
        !stop.is_cancelled(),
        "a wrong signature must not stop the helper"
    );
}

#[tokio::test]
async fn helper_rejects_replayed_request() {
    let stop = CancellationToken::new();
    let addr = live(&stop).await;
    let (conn, nonce_h) = connect(addr).await;
    let line = request("tok", &nonce_h, "stop");
    drop(conn);
    let (mut second, _) = connect(addr).await;
    second.write_all(line.as_bytes()).await.unwrap();
    assert_eq!(read_answer(&mut second).await, None);
    assert!(
        !stop.is_cancelled(),
        "a request of another connection must not stop the helper"
    );
}

#[tokio::test]
async fn helper_rejects_resplit_request() {
    let stop = CancellationToken::new();
    let addr = live(&stop).await;
    let (mut conn, nonce_h) = connect(addr).await;
    let nonce_c = "aa".repeat(16);
    let mac = request_mac("tok", &nonce_h, &nonce_c, "status");
    conn.write_all(format!("{mac} {nonce_c}s tatus\n").as_bytes())
        .await
        .unwrap();
    assert_eq!(read_answer(&mut conn).await, None);
    let (mut conn, nonce_h) = connect(addr).await;
    let mac = request_mac("tok", &nonce_h, "", "status");
    conn.write_all(format!("{mac} status\n").as_bytes())
        .await
        .unwrap();
    assert_eq!(read_answer(&mut conn).await, None);
}

#[tokio::test]
async fn helper_rejects_extra_field() {
    let stop = CancellationToken::new();
    let addr = live(&stop).await;
    let (mut conn, nonce_h) = connect(addr).await;
    let line = request("tok", &nonce_h, "stop");
    conn.write_all(format!("{} x\n", line.trim_end()).as_bytes())
        .await
        .unwrap();
    assert_eq!(read_answer(&mut conn).await, None);
    assert!(!stop.is_cancelled());
}

#[test]
fn mac_layout_matches_spec() {
    let key = blake3::derive_key("meshtown tunnel control v1", b"tok");
    let (nonce_h, nonce_c, json) = ("11".repeat(16), "22".repeat(16), r#"{"state":"running"}"#);
    let spec = |label: &str, rest: &[&str]| {
        blake3::keyed_hash(&key, format!("{label}{}", rest.concat()).as_bytes())
    };
    let want = spec("c", &[&nonce_h, &nonce_c, "status"]);
    assert_eq!(request_mac("tok", &nonce_h, &nonce_c, "status"), want);
    let want = spec("h", &[&nonce_c, "status", json]);
    assert_eq!(reply_mac("tok", &nonce_c, "status", json), want);
    assert_ne!(
        request_mac("tok", "a", "b", "c"),
        reply_mac("tok", "a", "b", "c")
    );
}
