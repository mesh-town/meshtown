use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;

use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};

use super::client::{ask, parse_reply, Cmd};
use super::control::{reply_mac, serve, Control};

async fn live(token: &str) -> (u16, CancellationToken) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let stop = CancellationToken::new();
    crate::node::output::spawn(serve(listener, Control::new(token, stop.clone(), "en0")));
    (port, stop)
}

#[tokio::test]
async fn client_status_roundtrip() {
    let (port, stop) = live("tok").await;
    let reply = ask(port, "tok", Cmd::Status).await.unwrap();
    assert_eq!(reply.state, "running");
    assert_eq!(reply.iface, "en0");
    let reply = ask(port, "tok", Cmd::Stop).await.unwrap();
    assert_eq!(reply.state, "stopping");
    assert!(stop.is_cancelled());
}

#[tokio::test]
async fn client_bad_token_is_error() {
    let (port, stop) = live("tok").await;
    assert!(ask(port, "wrong", Cmd::Stop).await.is_err());
    assert!(!stop.is_cancelled());
}

#[tokio::test(start_paused = true)]
async fn client_silent_helper_times_out() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    crate::node::output::spawn(async move {
        let _held = listener.accept().await;
        std::future::pending::<()>().await;
    });
    let err = ask(port, "tok", Cmd::Status).await.unwrap_err();
    assert!(err.to_string().contains("in time"), "{err}");
}

const NONCE: &str = "00112233445566778899aabbccddeeff";

/// An impostor on the port: sends a nonce, records the request line, answers with `reply(nonce_c, cmd)`.
async fn impostor(
    nonce: &'static str,
    reply: fn(&str, &str) -> String,
) -> (u16, tokio::task::JoinHandle<Vec<u8>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let seen = crate::node::output::spawn(async move {
        let (mut conn, _) = listener.accept().await.unwrap();
        conn.write_all(format!("{nonce}\n").as_bytes())
            .await
            .unwrap();
        let mut reader = BufReader::new(&mut conn);
        let mut line = String::new();
        reader.read_line(&mut line).await.unwrap();
        let mut parts = line.split_whitespace().skip(1);
        let (nonce_c, cmd) = (parts.next().unwrap(), parts.next().unwrap());
        let answer = reply(nonce_c, cmd);
        conn.write_all(format!("{answer}\n").as_bytes())
            .await
            .unwrap();
        let mut rest = Vec::new();
        let _ = conn.read_to_end(&mut rest).await;
        line.into_bytes()
    });
    (port, seen)
}

#[tokio::test]
async fn client_rejects_unsigned_reply() {
    let (port, _) = impostor(NONCE, |_, _| r#"{"state":"running"}"#.to_string()).await;
    assert!(ask(port, "tok", Cmd::Status).await.is_err());
    let (port, _) = impostor(NONCE, |_, _| {
        format!(r#"{{"state":"running"}} {}"#, "0".repeat(64))
    })
    .await;
    assert!(ask(port, "tok", Cmd::Status).await.is_err());
}

#[tokio::test]
async fn client_rejects_reply_for_other_nonce() {
    let (port, _) = impostor(NONCE, |_, cmd| {
        let json = r#"{"state":"running"}"#;
        format!("{json} {}", reply_mac("tok", "not-the-nonce", cmd, json))
    })
    .await;
    assert!(ask(port, "tok", Cmd::Status).await.is_err());
}

#[tokio::test]
async fn client_accepts_correctly_signed_reply() {
    let (port, _) = impostor(NONCE, |nonce_c, cmd| {
        let json = r#"{"state":"running","iface":"en9"}"#;
        format!("{json} {}", reply_mac("tok", nonce_c, cmd, json))
    })
    .await;
    assert_eq!(ask(port, "tok", Cmd::Status).await.unwrap().iface, "en9");
}

#[tokio::test]
async fn token_not_on_wire() {
    let token = "5ec2e7d1a0b34c9e8f6a7b1c2d3e4f5061728394a5b6c7d8e9f0a1b2c3d4e5f6";
    let (port, seen) = impostor(NONCE, |_, _| String::new()).await;
    let _ = ask(port, token, Cmd::Status).await;
    let bytes = seen.await.unwrap();
    let text = String::from_utf8_lossy(&bytes);
    assert!(
        !text.contains(token) && !text.contains(&token[..16]),
        "{text}"
    );
    let raw: Vec<u8> = (0..token.len() / 2)
        .map(|i| u8::from_str_radix(&token[2 * i..2 * i + 2], 16).unwrap())
        .collect();
    assert!(!bytes.windows(raw.len()).any(|w| w == raw.as_slice()));
}

#[tokio::test]
async fn client_rejects_malformed_nonce() {
    for nonce in [
        "zz",
        "",
        "00112233445566778899aabbccddee",
        "00112233445566778899aabbccddeeffaa",
    ] {
        let signed = |nonce_c: &str, cmd: &str| {
            let json = r#"{"state":"running"}"#;
            format!("{json} {}", reply_mac("tok", nonce_c, cmd, json))
        };
        let (port, _) = impostor(nonce, signed).await;
        assert!(ask(port, "tok", Cmd::Status).await.is_err(), "{nonce:?}");
    }
}

#[test]
fn reply_reason_is_read_or_empty() {
    let with = parse_reply(r#"{"state":"failed","iface":"","reason":"no adapter"}"#).unwrap();
    assert_eq!(with.state, "failed");
    assert_eq!(with.reason, "no adapter");
    let without = parse_reply(r#"{"state":"running","iface":"en0"}"#).unwrap();
    assert_eq!(without.reason, "");
}

#[test]
fn reply_without_proto_is_zero() {
    let reply = parse_reply(r#"{"state":"idle"}"#).unwrap();
    assert_eq!(reply.proto, 0);
}

#[test]
fn reply_with_proto() {
    let reply = parse_reply(r#"{"state":"idle","proto":1}"#).unwrap();
    assert_eq!(reply.proto, 1);
}
