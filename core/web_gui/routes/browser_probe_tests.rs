use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::Value;
use tower::ServiceExt;

use crate::web_gui::http::ConnInfo;
use crate::web_gui::test_host::{
    config_with_key, send, slot_handle, test_app, FakeHost, SnapNode, PORT,
};

const ID: &str = "0123456789abcdef0123456789abcdef";
const OTHER: &str = "ffffffffffffffffffffffffffffffff";

fn router_with(seen: &[&str]) -> axum::Router {
    let main = slot_handle(
        "main",
        SnapNode::new(Default::default()),
        config_with_key(None),
    );
    let host = FakeHost::new(vec![main]);
    host.set_probes_seen(seen);
    test_app(host).0
}

fn path(id: &str) -> String {
    format!("/api/browser-probe?id={id}")
}

#[tokio::test]
async fn seen_true_for_noted_id() {
    let (status, body) = send(&router_with(&[ID]), Method::GET, &path(ID), "").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["seen"], true);
}

#[tokio::test]
async fn seen_false_for_unknown_id() {
    let (status, body) = send(&router_with(&[ID]), Method::GET, &path(OTHER), "").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["seen"], false);
}

#[tokio::test]
async fn bad_id_is_400() {
    let router = router_with(&[ID]);
    for target in [
        path("abc"),
        path(&ID.to_uppercase()),
        path(&format!("{ID}0")),
        "/api/browser-probe".to_string(),
    ] {
        let (status, body) = send(&router, Method::GET, &target, "").await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{target}: {body}");
        assert_eq!(body["error"], "bad_probe");
    }
}

#[tokio::test]
async fn no_token_is_401() {
    let host = format!("127.0.0.1:{PORT}");
    let req = Request::builder()
        .method(Method::GET)
        .uri(path(ID))
        .header("host", host.as_str())
        .header("origin", format!("http://{host}"))
        .extension(ConnInfo::loopback(PORT))
        .body(Body::empty())
        .unwrap();
    let resp = router_with(&[ID]).oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let body: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    assert_eq!(body["error"], "bad_token");
}

#[tokio::test]
async fn post_is_405() {
    let (status, body) = send(&router_with(&[ID]), Method::POST, &path(ID), "").await;
    assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(body["error"], "bad_method");
}

#[tokio::test]
async fn host_without_proxy_answers_false() {
    let main = slot_handle(
        "main",
        SnapNode::new(Default::default()),
        config_with_key(None),
    );
    // This host has no proxy front, so its own `browser_probe_seen` finds no board and answers false.
    let host = crate::web_gui::single_slot_host(main.node.clone(), config_with_key(None));
    let (status, body) = send(&test_app(host).0, Method::GET, &path(ID), "").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["seen"], false);
}

#[tokio::test]
async fn single_slot_host_reads_probes_of_its_proxy_front() {
    let main = slot_handle(
        "main",
        SnapNode::new(Default::default()),
        config_with_key(None),
    );
    let settings = crate::config::config_file::ProcessSettings {
        socks_port: 0,
        ..Default::default()
    };
    let front = crate::proxy::ProxyFront::bind(&settings)
        .await
        .expect("a free loopback port");
    front.probes().note(ID);
    let host = crate::web_gui::single_slot_host_with_front(
        main.node.clone(),
        config_with_key(None),
        Some(front.clone()),
    );
    let router = test_app(host).0;

    let (_, seen) = send(&router, Method::GET, &path(ID), "").await;
    let (_, unseen) = send(&router, Method::GET, &path(OTHER), "").await;

    assert_eq!(seen["seen"], true);
    assert_eq!(unseen["seen"], false);
    front.close().await;
}
