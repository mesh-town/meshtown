//! `POST /api/auth/link` through a real listener on loopback: header-only, and it changes nothing. The body
//! `{"window":true}` asks for the link of the desktop window.
//! Tokens don't get into `assert!` texts.

#[path = "common/web_auth.rs"]
mod auth_common;
#[path = "common/web_listener.rs"]
mod common;
#[path = "common/web_listener_headers.rs"]
mod headers_common;
#[path = "common/web_listener_resp.rs"]
mod resp_common;
#[path = "common/web_auth_session.rs"]
mod session_common;

use meshtown_core::web_gui::DEFAULT_DRAIN;

use auth_common::*;
use common::{cleanup, run_config, scratch, start_web};
use resp_common::Resp;
use serde_json::Value;
use session_common::*;

async fn check(tag: &str, password: bool) {
    let dir = scratch(tag);
    let run = run_config(&dir);
    if password {
        write_password(&dir, PASSWORD_OK, 1000);
    }
    let (handle, _node) = start_web(&dir, &run).await;
    let port = handle.shared.port();
    let perm = file_token(&dir);
    let session = if password {
        login(port, PASSWORD_OK).1
    } else {
        exchange(port, &perm).1
    }
    .expect("session cookie");

    let query = format!("/api/auth/link?token={perm}");
    let denied = http(port, "POST", &query, &[], b"");
    assert_eq!(denied.status, 403);
    assert_eq!(body_json(&denied)["error"], "token_only");
    let by_cookie = with_cookie(port, &session, "POST", "/api/auth/link", None);
    assert_eq!(by_cookie.status, 403);

    let ok = http(
        port,
        "POST",
        "/api/auth/link",
        &[("X-Meshtown-Token", &perm)],
        b"",
    );
    assert_eq!(ok.status, 200);
    let body = body_json(&ok);
    assert_eq!(body["password_set"], password);
    assert_eq!(body["expires_sec"], 600);
    let first = body["urls"][0].as_str().expect("urls[0]");
    assert!(first.contains("127.0.0.1"));
    assert_eq!(first.contains("?token="), !password);

    assert_eq!(dir.join("web-password").exists(), password);
    let state = with_cookie(port, &session, "GET", "/api/state", None);
    assert_eq!(state.status, 200, "the open session must stay");
    handle.shutdown(DEFAULT_DRAIN).await;
    cleanup(&dir);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn link_without_password() {
    check("link-nopw", false).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn link_with_password() {
    check("link-pw", true).await;
}

const WINDOW_BODY: &[u8] = br#"{"window":true}"#;

/// `POST /api/auth/link` with the permanent token in the header.
fn ask_link(port: u16, perm: &str, body: &[u8]) -> Resp {
    let headers = [("X-Meshtown-Token", perm)];
    http(port, "POST", "/api/auth/link", &headers, body)
}

fn urls_of(resp: &Resp) -> Vec<String> {
    assert_eq!(resp.status, 200);
    let urls = body_json(resp)["urls"].clone();
    serde_json::from_value(urls).expect("urls")
}

/// `POST /api/auth/token`: `via` of the answer, and the cookie.
fn sign_in(port: u16, token: &str) -> (Value, String) {
    let body = serde_json::json!({"token": token}).to_string();
    let headers = [("Content-Type", "application/json")];
    let resp = http(port, "POST", "/api/auth/token", &headers, body.as_bytes());
    assert_eq!(resp.status, 200);
    let cookie = resp.headers()["set-cookie"].clone();
    let pair = cookie.split(';').next().expect("cookie pair").to_string();
    (body_json(&resp)["via"].clone(), pair)
}

fn token_of(url: &str) -> &str {
    url.split_once("?token=").expect("no token in the URL").1
}

/// A node on loopback, and its permanent token.
async fn node(
    tag: &str,
    password: bool,
) -> (
    std::path::PathBuf,
    meshtown_core::web_gui::WebHandle,
    String,
) {
    let dir = scratch(tag);
    let run = run_config(&dir);
    if password {
        write_password(&dir, PASSWORD_OK, 1000);
    }
    let (handle, _node) = start_web(&dir, &run).await;
    let perm = file_token(&dir);
    (dir, handle, perm)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn window_link_signs_in_as_the_token() {
    for (tag, password) in [("window-nopw", false), ("window-pw", true)] {
        let (dir, handle, perm) = node(tag, password).await;
        let port = handle.shared.port();
        let urls = urls_of(&ask_link(port, &perm, WINDOW_BODY));
        let (via, cookie) = sign_in(port, token_of(&urls[0]));
        assert_eq!(via, "token");
        let state = with_cookie(port, &cookie, "GET", "/api/state", None);
        assert_eq!(state.status, 200);
        handle.shutdown(DEFAULT_DRAIN).await;
        cleanup(&dir);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn window_link_is_one_loopback_address() {
    let (dir, handle, perm) = node("window-one", true).await;
    let port = handle.shared.port();
    let urls = urls_of(&ask_link(port, &perm, WINDOW_BODY));
    assert_eq!(urls.len(), 1);
    let start = format!("http://127.0.0.1:{port}/?token=");
    assert!(urls[0].starts_with(&start), "not a loopback link");
    assert!(!urls[0].contains(&perm), "the permanent token");
    handle.shutdown(DEFAULT_DRAIN).await;
    cleanup(&dir);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn window_link_needs_the_header_token() {
    let (dir, handle, perm) = node("window-header", false).await;
    let port = handle.shared.port();
    let session = exchange(port, &perm).1.expect("cookie");
    let query = format!("/api/auth/link?token={perm}");
    let by_query = http(port, "POST", &query, &[], WINDOW_BODY);
    assert_eq!(by_query.status, 403);
    let body = serde_json::json!({"window": true});
    let by_cookie = with_cookie(port, &session, "POST", "/api/auth/link", Some(body));
    assert_eq!(by_cookie.status, 403);
    handle.shutdown(DEFAULT_DRAIN).await;
    cleanup(&dir);
}

/// With a password the browser link has no token, so a window link would show.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn other_bodies_give_the_browser_link() {
    let (dir, handle, perm) = node("window-other", true).await;
    let port = handle.shared.port();
    let bodies: [&[u8]; 6] = [
        b"",
        b"not json",
        b"{}",
        br#"{"window":false}"#,
        br#"{"window":"true"}"#,
        br#"{"window":1}"#,
    ];
    for body in bodies {
        let urls = urls_of(&ask_link(port, &perm, body));
        assert!(!urls[0].contains("token="), "{body:?}");
    }
    handle.shutdown(DEFAULT_DRAIN).await;
    cleanup(&dir);
}
