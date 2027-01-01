//! Tests for `token_rotate.rs`: what a change of the page token ends.

use std::time::Instant;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use axum::Router;
use tower::ServiceExt;

use crate::web_gui::auth::tickets::Via;
use crate::web_gui::http::ConnInfo;
use crate::web_gui::test_host::{
    config_with_key, send, slot_handle, test_app, FakeHost, SnapNode, PORT,
};

#[tokio::test]
async fn rotate_drops_temp_tokens() {
    // given: an issued temporary token
    let node = SnapNode::new(Default::default());
    let slot = slot_handle("main", node, config_with_key(None));
    let (router, app) = test_app(FakeHost::new(vec![slot]));
    let temp = app
        .shared
        .auth
        .tickets
        .lock()
        .unwrap()
        .issue_temp(Via::TempToken, Instant::now())
        .unwrap();
    // when
    let (rotated, _) = send(&router, Method::POST, "/api/token/rotate", "").await;
    let body = format!(r#"{{"token":"{temp}"}}"#);
    let (exchanged, reply) = send(&router, Method::POST, "/api/auth/token", &body).await;
    // then
    assert_eq!(rotated, StatusCode::OK);
    assert_eq!(exchanged, StatusCode::UNAUTHORIZED);
    assert_eq!(reply["error"], "bad_token");
}

/// The status of a loopback request with only the cookie of the session `id`.
async fn status_in_session(router: &Router, method: Method, path: &str, id: &str) -> StatusCode {
    let host = format!("127.0.0.1:{PORT}");
    let req = Request::builder()
        .method(method)
        .uri(path)
        .header("origin", format!("http://{host}"))
        .header("host", host)
        .header("cookie", format!("mesh_test={id}"))
        .extension(ConnInfo::loopback(PORT))
        .body(Body::empty())
        .unwrap();
    router.clone().oneshot(req).await.unwrap().status()
}

#[tokio::test]
async fn rotate_keeps_only_its_own_session() {
    // given: two sessions of one client address
    let node = SnapNode::new(Default::default());
    let slot = slot_handle("main", node, config_with_key(None));
    let (router, app) = test_app(FakeHost::new(vec![slot]));
    let client = ConnInfo::loopback(PORT).client_addr.ip();
    let open = || {
        let mut tickets = app.shared.auth.tickets.lock().unwrap();
        tickets
            .open_session(Via::Password, client, Instant::now())
            .unwrap()
    };
    let (own, other) = (open(), open());
    // when
    let rotated = status_in_session(&router, Method::POST, "/api/token/rotate", &own).await;
    // then
    assert_eq!(rotated, StatusCode::OK);
    let own_status = status_in_session(&router, Method::GET, "/api/nets", &own).await;
    let other_status = status_in_session(&router, Method::GET, "/api/nets", &other).await;
    assert_eq!(own_status, StatusCode::OK);
    assert_eq!(other_status, StatusCode::UNAUTHORIZED);
}
