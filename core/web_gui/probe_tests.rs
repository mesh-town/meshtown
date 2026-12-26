use super::*;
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
    let (code, mut body) = stream_within(Duration::from_secs(5), port, "T", "/x").unwrap();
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
        let got = stream_within(Duration::from_secs(5), port, "T", "/x");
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
