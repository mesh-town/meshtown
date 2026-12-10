use axum::http::{Method, StatusCode};

use crate::web_gui::test_host::{config_with_key, send, slot_handle, test_app, FakeHost, SnapNode};

fn router() -> axum::Router {
    let main = slot_handle(
        "main",
        SnapNode::new(Default::default()),
        config_with_key(None),
    );
    test_app(FakeHost::new(vec![main])).0
}

const PATH: &str = "/api/exit-internal/check";

#[tokio::test]
async fn range_only_list_gives_empty_uncovered() {
    let body = r#"{"entries":["10.20.0.0/16"]}"#;
    let (status, json) = send(&router(), Method::POST, PATH, body).await;
    assert_eq!(status, StatusCode::OK, "{json}");
    assert_eq!(json["uncovered"], serde_json::json!([]));
}

#[tokio::test]
async fn bad_body_is_400() {
    let (status, json) = send(&router(), Method::POST, PATH, "{}").await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{json}");
    assert_eq!(json["error"], "bad_request");
}

#[tokio::test]
async fn get_is_not_allowed() {
    let (status, _) = send(&router(), Method::GET, PATH, "").await;
    assert_ne!(status, StatusCode::OK);
}
