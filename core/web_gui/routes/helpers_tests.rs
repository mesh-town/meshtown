//! Tests for `helpers.rs`: the middleware that rejects mutations while the node is stopping.

use std::sync::atomic::Ordering;

use axum::http::{Method, StatusCode};

use crate::web_gui::test_host::{send, test_app, FakeHost};

#[tokio::test]
async fn mutations_while_stopping_are_503_stopping() {
    // given
    let (router, app) = test_app(FakeHost::new(vec![]));
    app.stopping.store(true, Ordering::SeqCst);

    // when
    let (status, body) = send(&router, Method::POST, "/api/nets", "").await;

    // then
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(body["error"], "stopping");
    assert_eq!(body["message"], "Mesh Town is stopping");
}

#[tokio::test]
async fn no_network_is_409_no_town_and_busy_stays_busy() {
    use crate::web_gui::ActionError;
    use axum::body::to_bytes;

    let cases = [
        (ActionError::NoNetwork("no town".into()), "no_town"),
        (ActionError::Busy("later".into()), "busy"),
    ];
    for (err, code) in cases {
        let response = super::action_error(err);
        assert_eq!(response.status(), StatusCode::CONFLICT);
        let bytes = to_bytes(response.into_body(), 4096).await.unwrap();
        let body: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(body["error"], code);
    }
}
