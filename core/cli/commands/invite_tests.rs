use std::io::{Read, Write};
use std::net::TcpListener;

use serde_json::json;

use super::*;
use crate::cli::commands::client::Target;

fn node(base: &str) -> Node {
    let target = Target {
        path: "c.json".into(),
        dir: ".".into(),
        port: 1,
        config_given: false,
    };
    Node {
        target,
        base: base.into(),
        nets: json!({"nets": []}),
        explicit_net: false,
    }
}

#[test]
fn path_without_note_is_plain() {
    assert_eq!(invite_path(&node("/api"), None), "/api/network/invite");
}

#[test]
fn path_escapes_the_note_and_follows_the_slot() {
    assert_eq!(
        invite_path(&node("/api/net/k3j2h4"), Some("Ann & Bo")),
        "/api/net/k3j2h4/network/invite?for=Ann%20%26%20Bo"
    );
}

/// Takes one request on `listener`, answers `{}` and returns the head of the request.
fn one_request(listener: TcpListener) -> std::thread::JoinHandle<String> {
    std::thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        let mut head = Vec::new();
        let mut part = [0u8; 1024];
        while !head.windows(4).any(|w| w == b"\r\n\r\n") {
            let n = socket.read(&mut part).unwrap();
            assert!(n > 0, "the request ended before its head");
            head.extend_from_slice(&part[..n]);
        }
        let reply = "HTTP/1.0 200 OK\r\nContent-Length: 2\r\n\r\n{}";
        socket.write_all(reply.as_bytes()).unwrap();
        String::from_utf8(head).unwrap()
    })
}

#[test]
fn the_invite_is_asked_with_post() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut node = node("/api");
    node.target.port = listener.local_addr().unwrap().port();
    let request = one_request(listener);
    ask_invite(&node, Some("Bo")).unwrap();
    let head = request.join().unwrap();
    assert!(
        head.starts_with("POST /api/network/invite?for=Bo HTTP/1.0\r\n"),
        "{head}"
    );
    let origin = format!("Origin: http://127.0.0.1:{}\r\n", node.target.port);
    assert!(head.contains(&origin), "{head}");
}

#[test]
fn reply_without_invite_is_an_error() {
    assert!(print_invite(&json!({})).is_err());
}
