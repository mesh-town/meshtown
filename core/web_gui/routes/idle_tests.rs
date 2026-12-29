//! `POST /api/idle` hands the wish to the host.

use std::sync::Arc;

use axum::http::{Method, StatusCode};
use serde_json::json;

use crate::web_gui::test_host::{
    config_with_key, send, slot_handle, test_app, FakeHost, HostCall, SnapNode,
};

fn setup() -> (axum::Router, Arc<FakeHost>) {
    let slot = slot_handle(
        "main",
        SnapNode::new(Default::default()),
        config_with_key(None),
    );
    let host = FakeHost::new(vec![slot]);
    (test_app(host.clone()).0, host)
}

#[tokio::test]
async fn post_idle_calls_host() {
    let (router, host) = setup();
    for on in [true, false] {
        let body = json!({ "idle": on });
        let (status, reply) = send(&router, Method::POST, "/api/idle", &body.to_string()).await;
        assert_eq!(status, StatusCode::OK, "{reply}");
        assert_eq!(reply, body);
    }
    assert_eq!(
        host.calls(),
        vec![HostCall::SetIdle(true), HostCall::SetIdle(false)]
    );
}

#[tokio::test]
async fn post_without_bool_is_400() {
    let (router, host) = setup();
    for body in [r#"{}"#, r#"{"idle":"yes"}"#, r#"{"idle":1}"#] {
        let (status, reply) = send(&router, Method::POST, "/api/idle", body).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{body}: {reply}");
        assert_eq!(reply["error"], "bad_request", "{body}");
        assert_eq!(
            reply["message"], "field idle must be true or false",
            "{body}"
        );
    }
    assert_eq!(host.calls(), vec![]);
}

#[tokio::test]
async fn get_is_not_allowed() {
    let (router, host) = setup();
    let (status, reply) = send(&router, Method::GET, "/api/idle", "").await;
    assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(reply["error"], "bad_method");
    assert_eq!(host.calls(), vec![]);
}
