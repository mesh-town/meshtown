//! Tests for serving the pages from a directory (feature `ui-from-disk`). The directory is one per process
//! (`set_ui_dir` takes it once); each test uses its own files.

use std::path::PathBuf;
use std::sync::OnceLock;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use tower::ServiceExt;

use super::{file_of, set_ui_dir};
use crate::web_gui::http::ConnInfo;
use crate::web_gui::routes::pages::PAGES;
use crate::web_gui::test_host::{config_with_key, slot_handle, test_app, FakeHost, SnapNode};

static ROOT: OnceLock<PathBuf> = OnceLock::new();

/// A fresh page directory with one file per `PAGES` entry, plus the router that serves it.
fn setup() -> (PathBuf, Router) {
    let root = ROOT.get_or_init(|| {
        let root = std::env::temp_dir().join(format!("ui-disk-{}", std::process::id()));
        let ui = root.join("ui");
        for &(path, _, _) in PAGES {
            let file = ui.join(file_of(path));
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(&file, format!("original {path}")).unwrap();
        }
        std::fs::write(root.join("outside.txt"), "outside").unwrap();
        std::fs::write(ui.join("extra.txt"), "extra").unwrap();
        assert!(set_ui_dir(ui));
        root
    });
    let main = slot_handle(
        "main",
        SnapNode::new(Default::default()),
        config_with_key(None),
    );
    (root.clone(), test_app(FakeHost::new(vec![main])).0)
}

async fn get(router: &Router, path: &str) -> (StatusCode, axum::http::HeaderMap, String) {
    let req = Request::builder()
        .uri(path)
        .header("host", "127.0.0.1:1")
        .header("origin", "http://127.0.0.1:1")
        .extension(ConnInfo::loopback(1))
        .body(Body::empty())
        .unwrap();
    let resp = router.clone().oneshot(req).await.unwrap();
    let (parts, body) = resp.into_parts();
    let bytes = body.collect().await.unwrap().to_bytes();
    (
        parts.status,
        parts.headers,
        String::from_utf8_lossy(&bytes).into_owned(),
    )
}

#[tokio::test]
async fn ui_dir_serves_file_from_disk() {
    // given
    let (root, router) = setup();
    let (status, _, body) = get(&router, "/css/00-base.css").await;
    assert_eq!(
        (status, body.as_str()),
        (StatusCode::OK, "original /css/00-base.css")
    );
    // and: the root address serves the index page with the page type
    assert!(
        root.join("ui/index.html").is_file(),
        "the root address maps to index.html"
    );
    let (status, headers, body) = get(&router, "/").await;
    assert_eq!((status, body.as_str()), (StatusCode::OK, "original /"));
    assert_eq!(headers[header::CONTENT_TYPE], "text/html; charset=utf-8");
    // when: the file changes
    std::fs::write(root.join("ui/css/00-base.css"), "edited").unwrap();
    // then: the next answer has the new text and the same type
    let (status, headers, body) = get(&router, "/css/00-base.css").await;
    assert_eq!((status, body.as_str()), (StatusCode::OK, "edited"));
    assert_eq!(headers[header::CONTENT_TYPE], "text/css; charset=utf-8");
}

#[tokio::test]
async fn ui_dir_serves_only_pages_table() {
    // given: a file that is in the directory but not in PAGES
    let (_, router) = setup();
    // when / then
    for path in ["/extra.txt", "/css/", "/css", "/bundle/app.js.map"] {
        let (status, _, _) = get(&router, path).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{path}");
    }
}

#[tokio::test]
async fn ui_dir_rejects_path_outside_dir() {
    // given
    let (root, router) = setup();
    let outside = root.join("outside.txt");
    let absolute = format!("/{}", outside.display());
    let cases = [
        "/../outside.txt",
        "/css/../../outside.txt",
        "/%2e%2e/outside.txt",
        "/css/%2e%2e/%2e%2e/outside.txt",
        "/..%2foutside.txt",
        absolute.as_str(),
    ];
    // when / then
    for path in cases {
        let (status, _, body) = get(&router, path).await;
        assert_ne!(body, "outside", "{path}");
        assert_eq!(status, StatusCode::NOT_FOUND, "{path}");
    }
}

#[tokio::test]
async fn ui_dir_names_files_with_one_value() {
    // given: a directory of its own with an index that names one file
    let dir: &'static std::path::Path = Box::leak(
        std::env::temp_dir()
            .join(format!("ui-disk-index-{}", std::process::id()))
            .into_boxed_path(),
    );
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(dir.join("index.html"), "<script src=\"bundle/app.js\">").unwrap();
    // when
    let resp = super::serve_disk_index(dir, "abc".into()).await;
    // then
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(bytes.as_ref(), b"<script src=\"bundle/app.js?r=abc\">");
    // and: no index is 404
    std::fs::remove_file(dir.join("index.html")).unwrap();
    let resp = super::serve_disk_index(dir, "abc".into()).await;
    assert_eq!(resp.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn ui_dir_keeps_security_headers() {
    // given
    let (_, router) = setup();
    // when
    let (status, headers, _) = get(&router, "/css/10-shell.css").await;
    // then
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers[header::CACHE_CONTROL], "no-store");
    assert_eq!(headers["x-content-type-options"], "nosniff");
    let csp = headers["content-security-policy"].to_str().unwrap();
    assert!(csp.contains("default-src 'none'") && csp.contains("frame-ancestors 'none'"));
    // and: a foreign Origin is still refused
    let req = Request::builder()
        .uri("/css/10-shell.css")
        .header("host", "127.0.0.1:1")
        .header("origin", "http://evil.example")
        .extension(ConnInfo::loopback(1))
        .body(Body::empty())
        .unwrap();
    let resp = router.clone().oneshot(req).await.unwrap();
    assert_ne!(resp.status(), StatusCode::OK);
}
