//! Tests of `GET {base}/members/log`.

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use tower::ServiceExt;

use super::fixture::{line, log_node, send, setup, setup_bare, target, Answer};
use crate::web_gui::http::ConnInfo;
use crate::web_gui::test_host::{config_with_key, slot_handle, test_app, FakeHost};

const TEXT: &str = "first line\nsecond line\n";

/// The status, the content type and the raw body of `GET path`.
async fn fetch(router: &Router, path: &str) -> (StatusCode, String, String) {
    let port = crate::web_gui::test_host::PORT;
    let host = format!("127.0.0.1:{port}");
    let req = Request::builder()
        .uri(path)
        .header("host", host.as_str())
        .header("x-meshtown-token", crate::web_gui::test_host::TOKEN)
        .extension(ConnInfo::loopback(port))
        .body(Body::empty())
        .unwrap();
    let resp = router.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let kind = resp.headers().get(header::CONTENT_TYPE).cloned();
    let kind = kind.map_or_else(String::new, |v| v.to_str().unwrap().to_string());
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    (status, kind, String::from_utf8(bytes.to_vec()).unwrap())
}

fn path() -> String {
    format!("/api/members/log?id={}", target())
}

#[tokio::test]
async fn the_log_is_streamed_as_text() {
    let fx = setup(Answer::Log(TEXT));
    let (status, kind, body) = fetch(&fx.router, &path()).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(kind, "text/plain; charset=utf-8");
    assert_eq!(body, TEXT);
    assert_eq!(fx.seen(), [format!("log:{}", target())]);
}

#[tokio::test]
async fn each_refusal_has_its_code() {
    let codes = [
        "self_target",
        "member_offline",
        "denied_by_me",
        "denied_by_member",
        "log_closed",
        "log_busy",
        "log_empty",
        "log_unsupported",
        "log_failed",
    ];
    for code in codes {
        let fx = setup(Answer::Refused {
            code,
            message: "why",
        });
        let (status, body) = fx.get(&path()).await;
        assert_eq!(
            (status, &body["error"]),
            (StatusCode::CONFLICT, &code.into())
        );
        assert_eq!(body["message"], "why", "{code}");
    }
    let bare = setup_bare().get(&path()).await;
    assert_eq!(line(bare), "404 not_found");
}

#[tokio::test]
async fn an_id_is_required() {
    let fx = setup(Answer::Log(TEXT));
    for path in ["/api/members/log", "/api/members/log?id=%20"] {
        assert_eq!(line(fx.get(path).await), "400 bad_request", "{path}");
    }
    assert!(fx.seen().is_empty());
}

#[tokio::test]
async fn the_route_requires_auth() {
    let fx = setup(Answer::Log(TEXT));
    let (status, body) = send(&fx.router, "GET", &path(), "", None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{body}");
    assert!(!body.to_string().contains("first line"));
    assert!(fx.seen().is_empty());
}

#[tokio::test]
async fn another_town_uses_its_own_node() {
    let main = slot_handle("main", log_node("main log\n"), config_with_key(None));
    let other = slot_handle("ab2c3d", log_node("other log\n"), config_with_key(None));
    let router = test_app(FakeHost::new(vec![main, other])).0;
    let path = format!("/api/net/ab2c3d/members/log?id={}", target());
    assert_eq!(fetch(&router, &path).await.2, "other log\n");
}
