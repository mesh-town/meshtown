//! Tests of the sign-in request of the window: a node that proves the token, and a program that does not.

use std::path::Path;
use std::time::{Duration, Instant};

use super::*;
use crate::tray::app::local_api::tests::{start_fake, temp_dir, FAKE_TOKEN};
use crate::tray::test_tray::via_of;
use crate::tray::window_child::tests::{host, FakeProcState};
use crate::web_gui::page_proof::stranger::{Stranger, STRANGER_ANSWERS};

type Shared = std::sync::Arc<std::sync::Mutex<FakeProcState>>;

fn address(port: u16, token: &str) -> String {
    format!("http://127.0.0.1:{port}/?token={token}")
}

/// A window host with a live window.
fn live_window() -> (WindowHost, Shared) {
    let (window, shared) = host(true, false);
    assert!(window.open("http://127.0.0.1:1/"));
    (window, shared)
}

/// The lines that the window got after its first line.
fn loads(shared: &Shared) -> Vec<String> {
    shared.lock().unwrap().lines[1..].to_vec()
}

/// A node on a free port, and the handle that stops it.
async fn node(tag: &str) -> (crate::web_gui::WebHandle, std::path::PathBuf) {
    let dir = temp_dir(tag);
    let (handle, _node) = start_fake(0, &dir).await;
    (handle, dir)
}

async fn stop(handle: crate::web_gui::WebHandle, dir: &Path) {
    handle.shutdown(Duration::from_secs(2)).await;
    let _ = std::fs::remove_dir_all(dir);
}

/// Runs a blocking request outside the async threads.
async fn blocking(work: impl FnOnce() + Send + 'static) {
    crate::node::output::spawn_blocking(work).await.unwrap();
}

#[test]
fn request_line_is_strict() {
    assert_eq!(parse("signin"), Some(""));
    assert_eq!(parse("signin #peers/main"), Some("#peers/main"));
    assert_eq!(parse("signin #a_B-1/"), Some("#a_B-1/"));
    let longest = format!("signin #{}", "a".repeat(64));
    assert!(parse(&longest).is_some());
    let too_long = format!("signin #{}", "a".repeat(65));
    for bad in [
        too_long.as_str(),
        "",
        "signin ",
        "signin #",
        "signin#peers",
        "signin peers",
        "signin  #peers",
        "signin #peers\n",
        "signin\nopen http://127.0.0.1:7777/",
        "signin\r",
        "signin #pe ers",
        "signin #peers?x=1",
        "signin #%41",
        "signin ##",
        "signin #peers:1",
        "signing",
        "open http://127.0.0.1:1/",
    ] {
        assert_eq!(parse(bad), None, "{bad:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_proven_node_gives_the_window_a_one_time_link() {
    let (handle, dir) = node("sign-in").await;
    let port = handle.shared.port();
    let (window, shared) = live_window();
    blocking(move || {
        let page = move || Some(address(port, FAKE_TOKEN));
        serve(
            "signin #peers/main",
            Instant::now(),
            &Gate::new(),
            page,
            &window,
        );
    })
    .await;
    let got = loads(&shared);
    assert_eq!(got.len(), 1);
    let link = got[0].clone();
    blocking(move || assert_eq!(via_of(port, &link), "token")).await;
    let start = format!("load http://127.0.0.1:{port}/?token=");
    assert!(got[0].starts_with(&start) && got[0].ends_with("#peers/main"));
    assert!(
        !got[0].contains(FAKE_TOKEN),
        "the window got the permanent token"
    );
    stop(handle, &dir).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn one_link_in_ten_seconds() {
    let (handle, dir) = node("sign-in-limit").await;
    let port = handle.shared.port();
    let stranger = Stranger::start(STRANGER_ANSWERS[1]);
    let other = stranger.port;
    let (window, shared) = live_window();
    let seen = shared.clone();
    blocking(move || {
        let (gate, t0) = (Gate::new(), Instant::now());
        let ask = |millis: u64, port: u16| {
            let now = t0 + Duration::from_millis(millis);
            let page = move || Some(address(port, FAKE_TOKEN));
            serve("signin", now, &gate, page, &window);
            loads(&seen).len()
        };
        assert_eq!(ask(0, port), 1);
        assert_eq!(ask(9_999, port), 1, "too soon");
        assert_eq!(ask(10_000, other), 1, "refused");
        assert_eq!(ask(19_999, port), 1, "a refusal counts too");
        assert_eq!(ask(20_000, port), 2);
    })
    .await;
    stop(handle, &dir).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_bad_line_does_not_use_the_limit() {
    let (handle, dir) = node("sign-in-bad-line").await;
    let port = handle.shared.port();
    let (window, shared) = live_window();
    blocking(move || {
        let (gate, now) = (Gate::new(), Instant::now());
        let page = move || Some(address(port, FAKE_TOKEN));
        serve("signin #%", now, &gate, page, &window);
        serve("signin", now, &gate, page, &window);
    })
    .await;
    assert_eq!(loads(&shared).len(), 1);
    stop(handle, &dir).await;
}

#[test]
fn link_without_a_token_is_not_sent() {
    let (window, shared) = live_window();
    let page = || Some("http://127.0.0.1:1/".to_string());
    serve("signin", Instant::now(), &Gate::new(), page, &window);
    serve("signin", Instant::now(), &Gate::new(), || None, &window);
    assert!(loads(&shared).is_empty());
}

#[test]
fn an_address_without_a_token_is_not_loaded() {
    let (window, shared) = live_window();
    load_signed(Some("http://127.0.0.1:1/#peers".to_string()), &window);
    load_signed(None, &window);
    assert!(loads(&shared).is_empty());
    load_signed(Some("http://127.0.0.1:1/?token=T".to_string()), &window);
    assert_eq!(loads(&shared), ["load http://127.0.0.1:1/?token=T"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn request_reads_the_token_again() {
    let (handle, dir) = node("sign-in-reread").await;
    let port = handle.shared.port();
    let file = dir.join("page-token");
    std::fs::write(&file, "OLD").unwrap();
    let (window, shared) = live_window();
    let seen = shared.clone();
    blocking(move || {
        let (gate, t0) = (Gate::new(), Instant::now());
        let read = || {
            let token = std::fs::read_to_string(&file).ok()?;
            Some(address(port, &token))
        };
        serve("signin", t0, &gate, read, &window);
        assert!(loads(&seen).is_empty(), "the node does not know the token");
        std::fs::write(&file, FAKE_TOKEN).unwrap();
        serve("signin", t0 + MIN_GAP, &gate, read, &window);
    })
    .await;
    assert_eq!(loads(&shared).len(), 1);
    stop(handle, &dir).await;
}

#[test]
fn stranger_page_gets_no_link() {
    let stranger = Stranger::start(STRANGER_ANSWERS[0]);
    let port = stranger.port;
    let (window, shared) = live_window();
    let page = move || Some(address(port, "PERM"));
    serve("signin", Instant::now(), &Gate::new(), page, &window);
    assert!(loads(&shared).is_empty());
    assert!(!stranger.saw("PERM"));
}

#[test]
fn check_line_is_strict() {
    let (window, shared) = live_window();
    for bad in ["check ", "check x", " check", "checks", "Check", "check\r"] {
        let page = || panic!("no address for a bad line");
        serve(bad, Instant::now(), &Gate::new(), page, &window);
    }
    assert!(loads(&shared).is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn check_gives_proven_for_the_own_node() {
    let (handle, dir) = node("check").await;
    let port = handle.shared.port();
    let (window, shared) = live_window();
    blocking(move || {
        let page = move || Some(address(port, FAKE_TOKEN));
        serve("check", Instant::now(), &Gate::new(), page, &window);
    })
    .await;
    assert_eq!(loads(&shared), ["proven"]);
    stop(handle, &dir).await;
}

#[test]
fn check_gives_nothing_for_a_stranger() {
    let stranger = Stranger::start(STRANGER_ANSWERS[0]);
    let port = stranger.port;
    let (window, shared) = live_window();
    let page = move || Some(address(port, "PERM"));
    serve("check", Instant::now(), &Gate::new(), page, &window);
    serve("check", Instant::now(), &Gate::new(), || None, &window);
    assert!(loads(&shared).is_empty());
    assert!(stranger.connections() > 0);
    assert!(!stranger.saw("PERM"));
}

#[tokio::test(flavor = "multi_thread")]
async fn check_does_not_use_the_sign_in_limit() {
    let (handle, dir) = node("check-limit").await;
    let port = handle.shared.port();
    let (window, shared) = live_window();
    blocking(move || {
        let (gate, now) = (Gate::new(), Instant::now());
        let page = move || Some(address(port, FAKE_TOKEN));
        serve("check", now, &gate, page, &window);
        serve("check", now, &gate, page, &window);
        serve("signin", now, &gate, page, &window);
        serve("check", now, &gate, page, &window);
    })
    .await;
    let got = loads(&shared);
    assert_eq!(got.len(), 4, "{got:?}");
    assert!(got[2].starts_with("load http://"), "{got:?}");
    assert_eq!([&got[0], &got[1], &got[3]], ["proven"; 3]);
    stop(handle, &dir).await;
}
