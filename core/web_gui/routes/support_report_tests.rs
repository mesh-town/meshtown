//! Tests of `GET /api/support-report`: the three sections, the state, the masking and the authorisation.

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use serde_json::Value;
use tower::ServiceExt;

use crate::web_gui::http::ConnInfo;
use crate::web_gui::test_host::{
    config_with_key, send, slot_handle, test_app, FakeHost, SnapNode, PORT, TOKEN,
};

const INVITE: &str = "mesh-invite2-MFRGGZDFMZTWQ2LK";

struct Fixture {
    router: Router,
    node: Arc<SnapNode>,
}

fn setup() -> Fixture {
    let node = SnapNode::new(Default::default());
    let slot = slot_handle("main", node.clone(), config_with_key(None));
    let router = test_app(FakeHost::new(vec![slot])).0;
    Fixture { router, node }
}

/// One request from the loopback client: status, `content-disposition`, `content-type` and the body text.
async fn get(
    router: &Router,
    path: &str,
    with_token: bool,
) -> (StatusCode, String, String, String) {
    let host = format!("127.0.0.1:{PORT}");
    let mut req = Request::builder()
        .method(Method::GET)
        .uri(path)
        .header("host", host.as_str())
        .header("origin", format!("http://{host}"))
        .extension(ConnInfo::loopback(PORT));
    if with_token {
        req = req.header("x-meshtown-token", TOKEN);
    }
    let resp = router
        .clone()
        .oneshot(req.body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = resp.status();
    let header = |name: &str| {
        resp.headers()
            .get(name)
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default()
            .to_string()
    };
    let (disposition, kind) = (header("content-disposition"), header("content-type"));
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    (
        status,
        disposition,
        kind,
        String::from_utf8_lossy(&bytes).into_owned(),
    )
}

#[tokio::test]
async fn report_has_three_sections() {
    let f = setup();
    let (status, disposition, kind, body) = get(&f.router, "/api/support-report", true).await;
    assert_eq!(status, StatusCode::OK);
    assert!(disposition.starts_with("attachment;"), "{disposition}");
    assert!(
        disposition.contains("meshtown-report-boot1.txt"),
        "{disposition}"
    );
    assert_eq!(kind, "text/plain; charset=utf-8");
    for head in ["== Mesh Town support report ==", "== State ==", "== Log =="] {
        assert!(body.contains(head), "missing {head}");
    }
    assert!(
        body.contains(&format!("version: {}", env!("CARGO_PKG_VERSION"))),
        "{body}"
    );
}

#[tokio::test]
async fn report_state_matches_api_state() {
    let f = setup();
    let (_, api_state) = send(&f.router, Method::GET, "/api/state", "").await;
    let (_, _, _, body) = get(&f.router, "/api/support-report", true).await;
    let part = body.split("== State ==\n").nth(1).unwrap();
    let json = part.split("\n\n== Log ==").next().unwrap();
    let in_report: Value = serde_json::from_str(json).unwrap();
    assert_eq!(in_report, api_state);
}

#[tokio::test]
async fn report_masks_invite_code() {
    let f = setup();
    f.node.say("net", &format!("invite {INVITE} accepted"));
    let (_, _, _, body) = get(&f.router, "/api/support-report", true).await;
    assert!(!body.contains(INVITE), "{body}");
    assert!(body.contains("invite <redacted> accepted"), "{body}");
}

#[tokio::test]
async fn report_masks_page_token() {
    let f = setup();
    f.node.say("web", &format!("open /?token={TOKEN}"));
    let (_, _, _, body) = get(&f.router, "/api/support-report", true).await;
    assert!(!body.contains(TOKEN), "{body}");
}

#[tokio::test]
async fn report_requires_auth() {
    let f = setup();
    let want = get(&f.router, "/api/log/download", false).await;
    let got = get(&f.router, "/api/support-report", false).await;
    assert_ne!(want.0, StatusCode::OK);
    assert_eq!((got.0, got.3), (want.0, want.3));
}

#[tokio::test]
async fn report_accepts_query_token() {
    let f = setup();
    let path = format!("/api/support-report?token={TOKEN}");
    let (status, disposition, _, _) = get(&f.router, &path, false).await;
    assert_eq!(status, StatusCode::OK);
    assert!(disposition.starts_with("attachment;"), "{disposition}");
}

#[tokio::test]
async fn report_masks_sign_in_link() {
    const TEMP: &str = "TEMPTEMPTEMP9876543210ZYXWVTSRQPNMKHGFEDCBA2345";
    let f = setup();
    let line = format!(
        "Mesh Town page: http://127.0.0.1:{PORT}/?token={TEMP} — sign-in link, valid for 5 minutes, single use"
    );
    f.node.say("web", &line);
    let (_, _, _, body) = get(&f.router, "/api/support-report", true).await;
    assert!(!body.contains(TEMP), "{body}");
    assert!(body.contains("sign-in link"), "{body}");
}
