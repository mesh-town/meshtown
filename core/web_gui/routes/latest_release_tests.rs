//! Tests for `GET /api/latest-release`: the token, the cached tag and the routes that never call GitHub.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use serde_json::Value;
use tower::ServiceExt;

use crate::config::config_file::ListenAccess;
use crate::web_gui::auth::state::AuthState;
use crate::web_gui::http::ConnInfo;
use crate::web_gui::latest_release::ReleaseCache;
use crate::web_gui::test_host::{
    config_with_key, send, slot_handle, FakeHost, SnapNode, PORT, TOKEN,
};
use crate::web_gui::{App, WebShared};

/// A router whose cache asks `Some("v9.9.9")` instead of GitHub; the counter counts the asks.
fn router_counting() -> (Router, Arc<AtomicUsize>) {
    let asks = Arc::new(AtomicUsize::new(0));
    let counter = asks.clone();
    let cache = ReleaseCache::with_fetcher(Arc::new(move || {
        counter.fetch_add(1, Ordering::SeqCst);
        Box::pin(async { Some("v9.9.9".to_string()) })
    }));
    let main = slot_handle(
        "main",
        SnapNode::new(Default::default()),
        config_with_key(None),
    );
    let auth = AuthState::new("mesh_test".to_string(), None, ListenAccess::Localhost);
    let mut shared = WebShared::new(PORT, TOKEN.to_string(), auth);
    shared.release = cache;
    let app = Arc::new(App {
        shared: Arc::new(shared),
        host: FakeHost::new(vec![main]),
        token_dir: None,
        stopping: std::sync::atomic::AtomicBool::new(false),
        pending_invites: Default::default(),
    });
    (crate::web_gui::routes::router(app), asks)
}

async fn settle() {
    for _ in 0..20 {
        tokio::task::yield_now().await;
    }
}

#[tokio::test]
async fn route_needs_the_token() {
    let (router, asks) = router_counting();
    let host = format!("127.0.0.1:{PORT}");
    let req = Request::builder()
        .uri("/api/latest-release")
        .header("host", host.as_str())
        .header("origin", format!("http://{host}"))
        .extension(ConnInfo::loopback(PORT))
        .body(Body::empty())
        .unwrap();
    let resp = router.clone().oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(body["error"], "bad_token");
    let (status, _) = send(&router, Method::POST, "/api/latest-release", "").await;
    assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(asks.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn route_returns_the_cached_tag() {
    let (router, asks) = router_counting();
    let (status, body) = send(&router, Method::GET, "/api/latest-release", "").await;
    assert_eq!(
        (status, body),
        (StatusCode::OK, serde_json::json!({"tag": null}))
    );
    settle().await;
    let (_, body) = send(&router, Method::GET, "/api/latest-release", "").await;
    assert_eq!(body, serde_json::json!({"tag": "v9.9.9"}));
    assert_eq!(asks.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn other_routes_never_call_github() {
    let (router, asks) = router_counting();
    for path in ["/api/state", "/api/overview"] {
        send(&router, Method::GET, path, "").await;
    }
    settle().await;
    assert_eq!(asks.load(Ordering::SeqCst), 0);
}
