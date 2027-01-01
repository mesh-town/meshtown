//! Tests for the answer to a request for a service worker script, through the full router.

use axum::body::{to_bytes, Body};
use axum::http::{header, HeaderMap, Method, Request, StatusCode};
use axum::Router;
use tower::ServiceExt;

use crate::web_gui::http::ConnInfo;
use crate::web_gui::test_host::{config_with_key, slot_handle, test_app, FakeHost, SnapNode};

const PATHS: [&str; 4] = ["/", "/sw.js", "/x/sw.js", "/api/state"];
const OWN_HOST: &str = "127.0.0.1:1";

#[tokio::test]
async fn worker_script_request_gets_the_reset_script() {
    let router = router();
    for path in PATHS {
        let answer = ask(&router, Method::GET, path, OWN_HOST, Some("script")).await;
        assert_reset(&answer, path);
    }
}

#[tokio::test]
async fn a_request_that_the_guard_refuses_gets_the_script() {
    // given: a foreign host, which the guard refuses
    let router = router();
    let plain = ask(&router, Method::GET, "/sw.js", "evil.example", None).await;
    assert_eq!(plain.0, StatusCode::FORBIDDEN, "the guard refuses it");
    // when
    let answer = ask(
        &router,
        Method::GET,
        "/sw.js",
        "evil.example",
        Some("script"),
    )
    .await;
    // then: the script, with the headers of the page
    assert_reset(&answer, "/sw.js");
}

#[tokio::test]
async fn plain_request_gets_the_usual_answer() {
    let router = router();
    for value in [None, Some("other")] {
        let (status, headers, body) = ask(&router, Method::GET, "/sw.js", OWN_HOST, value).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{value:?}");
        assert!(!headers.contains_key("service-worker-allowed"));
        assert!(!body.contains("unregister"));
    }
}

#[tokio::test]
async fn only_get_is_answered() {
    let router = router();
    for method in [Method::HEAD, Method::POST, Method::PUT, Method::OPTIONS] {
        let (_, headers, body) =
            ask(&router, method.clone(), "/sw.js", OWN_HOST, Some("script")).await;
        assert!(!headers.contains_key("service-worker-allowed"), "{method}");
        assert!(!body.contains("unregister"), "{method}");
    }
}

fn assert_reset((status, headers, body): &(StatusCode, HeaderMap, String), path: &str) {
    assert_eq!(*status, StatusCode::OK, "{path}");
    assert_eq!(
        headers[header::CONTENT_TYPE],
        "text/javascript; charset=utf-8",
        "{path}"
    );
    assert_eq!(headers["service-worker-allowed"], "/", "{path}");
    assert_eq!(headers[header::CACHE_CONTROL], "no-store", "{path}");
    assert_eq!(headers["x-content-type-options"], "nosniff", "{path}");
    assert!(headers.contains_key("content-security-policy"), "{path}");
    assert!(body.contains("self.skipWaiting()"), "{path}");
    assert!(body.contains("self.registration.unregister()"), "{path}");
}

fn router() -> Router {
    let main = slot_handle(
        "main",
        SnapNode::new(Default::default()),
        config_with_key(None),
    );
    test_app(FakeHost::new(vec![main])).0
}

async fn ask(
    router: &Router,
    method: Method,
    path: &str,
    host: &str,
    worker: Option<&str>,
) -> (StatusCode, HeaderMap, String) {
    let mut req = Request::builder()
        .method(method)
        .uri(path)
        .header("host", host)
        .extension(ConnInfo::loopback(1));
    if let Some(value) = worker {
        req = req.header("service-worker", value);
    }
    let resp = router
        .clone()
        .oneshot(req.body(Body::empty()).unwrap())
        .await
        .unwrap();
    let (parts, body) = resp.into_parts();
    let bytes = to_bytes(body, usize::MAX).await.unwrap();
    (
        parts.status,
        parts.headers,
        String::from_utf8_lossy(&bytes).into_owned(),
    )
}
