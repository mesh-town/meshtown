//! Tests for `token_rotate.rs`: what a change of the page token ends.

use std::time::Instant;

use axum::http::{Method, StatusCode};

use crate::web_gui::test_host::{config_with_key, send, slot_handle, test_app, FakeHost, SnapNode};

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
        .issue_temp(Instant::now())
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
