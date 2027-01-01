use super::*;
use crate::web_gui::page_proof::test_support::proof_reply;
use std::io::{Read, Write};

#[test]
fn request_has_host_origin_and_token() {
    let r = request_text(7777, "T", "PUT", "/api/config", Some("{}"));
    assert!(r.starts_with("PUT /api/config HTTP/1.0\r\n"), "{r}");
    assert!(r.contains("Host: 127.0.0.1:7777\r\n"), "{r}");
    assert!(r.contains("Origin: http://127.0.0.1:7777\r\n"), "{r}");
    assert!(r.contains("X-Meshtown-Token: T\r\n"), "{r}");
    assert!(r.ends_with("\r\n\r\n{}"), "{r}");
}

#[test]
fn response_gives_code_and_body() {
    let (code, body) = parse_response(b"HTTP/1.0 403 Forbidden\r\nA: b\r\n\r\n{\"x\":1}").unwrap();
    assert_eq!((code, body.as_str()), (403, "{\"x\":1}"));
}

#[test]
fn garbage_is_other_error() {
    match parse_response(b"hello") {
        Err(LinkError::NotNode) => {}
        other => panic!("{other:?}"),
    }
}

#[test]
fn closed_port_is_not_running() {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    drop(l);
    // Windows retries a refused connection to localhost for about two seconds before reporting it.
    assert!(matches!(
        call_within(Duration::from_secs(5), port, "T", "GET", "/", None),
        Err(LinkError::NotRunning)
    ));
}

#[test]
fn status_body_needs_the_sign_in_fields() {
    assert!(is_status_body(
        r#"{"password_set":true,"access":"localhost","listening":"localhost","via":null}"#
    ));
    assert!(!is_status_body(r#"{"access":"x"}"#));
    assert!(!is_status_body("<html></html>"));
}

#[test]
fn silent_listener_is_not_a_node() {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    assert!(!node_page_answers(port));
}

#[test]
fn listener_with_status_json_is_a_node() {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let server = std::thread::spawn(move || {
        let (mut conn, _) = l.accept().unwrap();
        let mut buf = [0u8; 1024];
        let _ = conn.read(&mut buf);
        let body =
            r#"{"password_set":false,"access":"localhost","listening":"localhost","via":null}"#;
        let _ = write!(conn, "HTTP/1.0 200 OK\r\n\r\n{body}");
    });
    assert!(node_page_answers(port));
    server.join().unwrap();
}

#[test]
fn request_omits_token_with_crlf() {
    let r = request_text(7777, "bad\r\nX-Evil: 1", "GET", "/api/state", None);
    assert!(!r.contains("X-Meshtown-Token"), "{r}");
    assert!(!r.contains("X-Evil"), "{r}");
}

#[test]
fn request_omits_token_outside_alphanumerics() {
    for token in ["", "a b", "a-b", "tok\n", "tök"] {
        let r = request_text(7777, token, "GET", "/api/state", None);
        assert!(!r.contains("X-Meshtown-Token"), "{token:?}: {r}");
    }
}

#[test]
fn request_on_port_80_has_host_without_port() {
    let r = request_text(80, "T", "GET", "/api/state", None);
    assert!(r.contains("Host: 127.0.0.1\r\n"), "{r}");
    assert!(r.contains("Origin: http://127.0.0.1\r\n"), "{r}");
}

/// A server that answers one request with `first`, waits for `go`, sends `second` and closes.
fn two_parts(
    first: Vec<u8>,
    second: &'static [u8],
) -> (
    u16,
    std::sync::mpsc::Sender<()>,
    std::thread::JoinHandle<()>,
) {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let (go, wait) = std::sync::mpsc::channel::<()>();
    let server = std::thread::spawn(move || {
        let (mut conn, _) = l.accept().unwrap();
        let _ = conn.read(&mut [0u8; 1024]);
        let _ = conn.write_all(&first);
        let _ = wait.recv_timeout(Duration::from_secs(10));
        let _ = conn.write_all(second);
    });
    (port, go, server)
}

#[test]
fn a_stream_gives_the_body_as_it_arrives() {
    let head = b"HTTP/1.0 200 OK\r\nA: b\r\n\r\nfirst".to_vec();
    let (port, go, server) = two_parts(head, b" second");
    let (code, mut body) = stream_within(Duration::from_secs(5), port, "", "/x").unwrap();
    assert_eq!(code, 200);
    let mut first = [0u8; 5];
    body.read_exact(&mut first).unwrap();
    assert_eq!(&first, b"first");
    go.send(()).unwrap();
    let mut rest = String::new();
    body.read_to_string(&mut rest).unwrap();
    assert_eq!(rest, " second");
    server.join().unwrap();
}

#[test]
fn a_head_without_an_end_is_not_a_node() {
    let endless = [b"HTTP/1.0 200 OK\r\nA: ".to_vec(), vec![b'a'; 70_000]].concat();
    for head in [b"HTTP/1.0 200 OK\r\nA: b\r\n".to_vec(), endless] {
        let long = head.len() > 1000;
        let (port, go, server) = two_parts(head, b"");
        // A short head ends with a closed connection; a long one stays open.
        if !long {
            go.send(()).unwrap();
        }
        let got = stream_within(Duration::from_secs(5), port, "", "/x");
        assert!(matches!(got, Err(LinkError::NotNode)), "long head: {long}");
        let _ = go.send(());
        server.join().unwrap();
    }
}

/// Gives one byte for each read.
struct ByByte<'a>(&'a [u8]);

impl Read for ByByte<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let one = buf.len().min(1);
        self.0.read(&mut buf[..one])
    }
}

#[test]
fn a_head_split_between_reads_is_whole() {
    let mut page = ByByte(b"HTTP/1.0 200 OK\r\nA: b\r\n\r\nbody");
    let (code, mut body) = read_head(&mut page).expect("a head");
    page.read_to_end(&mut body).expect("the rest");
    assert_eq!((code, body.as_slice()), (200, &b"body"[..]));
}

use crate::web_gui::page_proof::stranger::{Stranger, STRANGER_ANSWERS};

const TOKEN: &str = "0123456789ABCDEFGHJKMNPQRSTVWXYZ0123456789ABCDEFGHJK";

#[test]
fn token_is_not_sent_to_a_stranger_on_the_page_port() {
    for answer in STRANGER_ANSWERS {
        let stranger = Stranger::start(answer);
        let got = call_within(
            Duration::from_secs(5),
            stranger.port,
            TOKEN,
            "GET",
            "/api/state",
            None,
        );
        assert!(!stranger.saw(TOKEN), "{answer}: {got:?}");
        assert!(
            matches!(got, Err(LinkError::NotProven)),
            "{answer}: {got:?}"
        );
    }
}

#[test]
fn a_stream_sends_no_token_to_a_stranger() {
    for answer in STRANGER_ANSWERS {
        let stranger = Stranger::start(answer);
        let got = stream_within(Duration::from_secs(5), stranger.port, TOKEN, "/x");
        assert!(!stranger.saw(TOKEN), "{answer}");
        assert!(matches!(got, Err(LinkError::NotProven)), "{answer}");
    }
}

/// A node that proves `TOKEN`, then answers one request; it gives the text of that request.
fn proving_node() -> (u16, std::thread::JoinHandle<String>) {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let server = std::thread::spawn(move || {
        let (mut conn, _) = l.accept().unwrap();
        let mut buf = [0u8; 2048];
        let n = conn.read(&mut buf).unwrap();
        let proof = proof_reply(&buf[..n], TOKEN, port).expect("the proof request first");
        assert!(!String::from_utf8_lossy(&buf[..n]).contains(TOKEN));
        conn.write_all(proof.as_bytes()).unwrap();
        let n = conn.read(&mut buf).unwrap();
        let _ = conn.write_all(b"HTTP/1.0 200 OK\r\n\r\nyes");
        String::from_utf8_lossy(&buf[..n]).into_owned()
    });
    (port, server)
}

#[test]
fn token_follows_the_proof_on_the_same_connection() {
    let (port, server) = proving_node();
    let got = call_within(Duration::from_secs(5), port, TOKEN, "GET", "/x", None);
    assert_eq!(got.unwrap(), (200, "yes".to_string()));
    let request = server.join().unwrap();
    assert!(request.starts_with("GET /x HTTP/1.0\r\n"), "{request}");
    assert!(request.contains(TOKEN), "{request}");
}

#[test]
fn slow_proof_ends_at_the_deadline() {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let server = std::thread::spawn(move || {
        let (mut conn, _) = l.accept().unwrap();
        let _ = conn.read(&mut [0u8; 1024]);
        // Each byte arrives in time for one read; the whole reply does not arrive.
        for byte in b"HTTP/1.1 200 OK\r\nContent-Length: 76\r\nA: bbbbbbbbbbbbbbbbbbbb" {
            if conn.write_all(&[*byte]).is_err() {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    });
    let started = std::time::Instant::now();
    let got = call_within(Duration::from_millis(500), port, TOKEN, "GET", "/x", None);
    assert!(matches!(got, Err(LinkError::Io(_))), "{got:?}");
    assert!(started.elapsed() < Duration::from_secs(3));
    server.join().unwrap();
}

#[test]
fn long_proof_reply_is_refused() {
    let head = [b"HTTP/1.1 200 OK\r\nA: ".to_vec(), vec![b'a'; 9000]].concat();
    let (port, go, server) = two_parts(head, b"");
    let got = call_within(Duration::from_secs(5), port, TOKEN, "GET", "/x", None);
    assert!(matches!(got, Err(LinkError::NotProven)), "{got:?}");
    let _ = go.send(());
    server.join().unwrap();
}

#[test]
fn request_without_a_token_needs_no_proof() {
    let (port, go, server) = two_parts(b"HTTP/1.0 200 OK\r\n\r\nopen".to_vec(), b"");
    go.send(()).unwrap();
    let got = call_within(Duration::from_secs(5), port, "", "GET", "/x", None);
    assert_eq!(got.unwrap(), (200, "open".to_string()));
    server.join().unwrap();
}

#[test]
fn a_node_proves_only_its_own_token() {
    let stranger = Stranger::start(STRANGER_ANSWERS[0]);
    assert!(!node_proves_token(stranger.port, TOKEN));
    assert!(!node_proves_token(stranger.port, ""));
    let (port, server) = proving_node_without_request();
    assert!(node_proves_token(port, TOKEN));
    server.join().unwrap();
}

/// A node that proves `TOKEN` and receives nothing more.
fn proving_node_without_request() -> (u16, std::thread::JoinHandle<()>) {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let server = std::thread::spawn(move || {
        let (mut conn, _) = l.accept().unwrap();
        let mut buf = [0u8; 2048];
        let n = conn.read(&mut buf).unwrap();
        let proof = proof_reply(&buf[..n], TOKEN, port).expect("the proof request");
        conn.write_all(proof.as_bytes()).unwrap();
        assert_eq!(conn.read(&mut buf).unwrap(), 0, "no request follows");
    });
    (port, server)
}

#[test]
fn a_proof_without_an_http_reply_is_not_a_node() {
    for head in [b"SSH-2.0 x\r\n\r\n".to_vec(), Vec::new()] {
        let (port, go, server) = two_parts(head, b"");
        go.send(()).unwrap();
        let got = call_within(Duration::from_secs(5), port, TOKEN, "GET", "/x", None);
        assert!(matches!(got, Err(LinkError::NotNode)), "{got:?}");
        server.join().unwrap();
    }
}

/// The proof and the reply each take less than the limit; together they take more.
#[test]
fn the_reply_has_its_own_limit_after_a_slow_proof() {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let server = std::thread::spawn(move || {
        let (mut conn, _) = l.accept().unwrap();
        let mut buf = [0u8; 2048];
        let n = conn.read(&mut buf).unwrap();
        let proof = proof_reply(&buf[..n], TOKEN, port).expect("the proof request");
        // The proof arrives in two parts, so the last wait for it is short.
        std::thread::sleep(Duration::from_millis(1200));
        let (first, rest) = proof.split_at(20);
        conn.write_all(first.as_bytes()).unwrap();
        std::thread::sleep(Duration::from_millis(50));
        conn.write_all(rest.as_bytes()).unwrap();
        let _ = conn.read(&mut buf);
        std::thread::sleep(Duration::from_millis(900));
        let _ = conn.write_all(b"HTTP/1.0 200 OK\r\n\r\nlate");
    });
    let got = call_within(Duration::from_millis(1500), port, TOKEN, "GET", "/x", None);
    assert_eq!(got.unwrap(), (200, "late".to_string()));
    server.join().unwrap();
}
