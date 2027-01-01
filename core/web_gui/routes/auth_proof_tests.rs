//! `GET /api/auth/proof`.

use axum::body::Body;
use axum::http::{Request, StatusCode};
use tower::ServiceExt;

use crate::web_gui::http::ConnInfo;
use crate::web_gui::page_proof::{proof, PROOF_PATH};
use crate::web_gui::test_host::{config_with_key, slot_handle, test_app, FakeHost, SnapNode, PORT};

const NONCE: &str = "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";

fn app() -> (axum::Router, std::sync::Arc<crate::web_gui::App>) {
    let main = slot_handle(
        "main",
        SnapNode::new(Default::default()),
        config_with_key(None),
    );
    test_app(FakeHost::new(vec![main]))
}

/// A request without a token or a cookie that arrived on the local address `local`.
async fn ask(router: &axum::Router, local: &str, query: &str) -> (StatusCode, serde_json::Value) {
    let conn = ConnInfo {
        client_addr: "127.0.0.1:50000".parse().unwrap(),
        local: local.parse().unwrap(),
    };
    let req = Request::builder()
        .uri(format!("{PROOF_PATH}{query}"))
        .header("host", local)
        .extension(conn)
        .body(Body::empty())
        .unwrap();
    let resp = router.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = axum::body::to_bytes(resp.into_body(), 4096).await.unwrap();
    (status, serde_json::from_slice(&bytes).unwrap_or_default())
}

fn local() -> String {
    format!("127.0.0.1:{PORT}")
}

#[tokio::test]
async fn proof_opens_without_credentials() {
    let (router, app) = app();
    let (status, body) = ask(&router, &local(), &format!("?nonce={NONCE}")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let wanted = proof(&app.shared.token(), local().parse().unwrap(), NONCE);
    assert_eq!(body["proof"], wanted.as_str());
}

#[tokio::test]
async fn bad_nonce_is_400() {
    let (router, _app) = app();
    let bad = [
        String::new(),
        "?other=1".to_string(),
        format!("?nonce={}", &NONCE[1..]),
        format!("?nonce={NONCE}0"),
        format!("?nonce={}", NONCE.to_uppercase()),
        format!("?nonce={}g", &NONCE[1..]),
        format!("?nonce={NONCE}&nonce={NONCE}"),
    ];
    for query in bad {
        let (status, body) = ask(&router, &local(), &query).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{query}: {body}");
        assert_eq!(body["error"], "bad_request", "{query}");
    }
}

#[tokio::test]
async fn proof_follows_the_rotated_token() {
    let (router, app) = app();
    let query = format!("?nonce={NONCE}");
    let before = ask(&router, &local(), &query).await.1;
    app.shared.set_token("NEWTOKEN".to_string());
    let after = ask(&router, &local(), &query).await.1;
    let wanted = proof("NEWTOKEN", local().parse().unwrap(), NONCE);
    assert_eq!(after["proof"], wanted.as_str());
    assert_ne!(before["proof"], after["proof"]);
}

#[tokio::test]
async fn proof_uses_the_address_of_the_connection() {
    let (_router, app) = app();
    let query = format!("?nonce={NONCE}");
    let mapped = format!("[::ffff:127.0.0.1]:{PORT}");
    for (arrived, signed) in [
        ("127.0.0.1:80", "127.0.0.1:80"),
        ("127.0.0.2:7000", "127.0.0.2:7000"),
        (mapped.as_str(), local().as_str()),
    ] {
        let conn = ConnInfo {
            client_addr: "127.0.0.1:50000".parse().unwrap(),
            local: arrived.parse().unwrap(),
        };
        let resp = super::proof_handler(
            axum::extract::State(app.clone()),
            axum::extract::Extension(conn),
            format!("{PROOF_PATH}{query}").parse().unwrap(),
        )
        .await;
        let bytes = axum::body::to_bytes(resp.into_body(), 4096).await.unwrap();
        let body: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        let wanted = proof(&app.shared.token(), signed.parse().unwrap(), NONCE);
        assert_eq!(body["proof"], wanted.as_str(), "{arrived}");
    }
}
