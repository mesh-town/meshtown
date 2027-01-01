//! Tests for serving static pages: the entry for the built `bundle/app.js`, the `serve_page` response and
//! the names of the files in the index.

use axum::body::{to_bytes, Body};
use axum::http::{header, HeaderMap, HeaderValue, Request, StatusCode};
use axum::Router;
use tower::ServiceExt;

use super::{register, serve_index, serve_page, RouteTable, CSS, HTML, JS, PAGES};
use crate::gzip::inflate_gzip;
use crate::web_gui::http::ConnInfo;
use crate::web_gui::test_host::{config_with_key, slot_handle, test_app, FakeHost, SnapNode};

mod bundle_app_js {
    use super::*;

    #[test]
    fn is_listed_in_pages_as_javascript() {
        // given
        let entry = page_entry("/bundle/app.js");
        // then
        assert_eq!(entry.1, JS, "type of the /bundle/app.js entry");
        assert_eq!(JS, "text/javascript; charset=utf-8");
    }

    #[tokio::test]
    async fn is_served_with_200_and_javascript_type() {
        // given
        let (_, content_type, body) = page_entry("/bundle/app.js");
        // when
        let resp = serve_page(HeaderMap::new(), content_type, body).await;
        // then
        assert_eq!(resp.status(), StatusCode::OK);
        assert_eq!(
            resp.headers().get(header::CONTENT_TYPE).unwrap(),
            "text/javascript; charset=utf-8"
        );
        assert!(resp.headers().get(header::CONTENT_ENCODING).is_none());
        let bytes = to_bytes(resp.into_body(), usize::MAX).await.unwrap();
        assert_eq!(bytes.as_ref(), bundle_on_disk().as_bytes());
    }

    #[tokio::test]
    async fn serves_gzip_body_when_client_accepts_gzip() {
        // given
        let (_, content_type, body) = page_entry("/bundle/app.js");
        let mut headers = HeaderMap::new();
        headers.insert(header::ACCEPT_ENCODING, HeaderValue::from_static("gzip"));
        // when
        let resp = serve_page(headers, content_type, body).await;
        // then
        assert_eq!(resp.status(), StatusCode::OK);
        assert_eq!(resp.headers()[header::CONTENT_TYPE], JS);
        assert_eq!(resp.headers()[header::CONTENT_ENCODING], "gzip");
        assert_eq!(resp.headers()[header::VARY], "Accept-Encoding");
        let bytes = to_bytes(resp.into_body(), usize::MAX).await.unwrap();
        assert_eq!(bytes.as_ref(), body);
    }

    #[tokio::test]
    async fn plain_answer_also_varies_on_encoding() {
        // given
        let (_, content_type, body) = page_entry("/bundle/app.js");
        // when
        let resp = serve_page(HeaderMap::new(), content_type, body).await;
        // then
        assert_eq!(resp.headers()[header::VARY], "Accept-Encoding");
    }

    #[tokio::test]
    async fn corrupt_body_gives_500() {
        // when
        let resp = serve_page(HeaderMap::new(), JS, b"not gzip").await;
        // then
        assert_eq!(resp.status(), StatusCode::INTERNAL_SERVER_ERROR);
    }
}

mod pages_table {
    use super::*;

    #[test]
    fn no_classic_scripts_are_served() {
        // given: the page is one Vue module, there are no classic scripts
        let classic: Vec<_> = PAGES.iter().filter(|e| e.0.starts_with("/js/")).collect();
        // then
        assert!(
            classic.is_empty(),
            "classic scripts remain: {:?}",
            classic.iter().map(|e| e.0).collect::<Vec<_>>()
        );
    }

    #[test]
    fn every_entry_inflates_to_its_file_on_disk() {
        // given: eleven entries, each the gzip form of a file under `ui/`
        for entry in PAGES {
            let rel = if entry.0 == "/" {
                "index.html"
            } else {
                &entry.0[1..]
            };
            let path = format!("{}/web_gui/ui/{rel}", env!("CARGO_MANIFEST_DIR"));
            // then
            let on_disk = std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
            assert_eq!(page_text(entry.0).as_bytes(), on_disk, "{}", entry.0);
        }
    }

    #[test]
    fn every_css_link_is_served() {
        // given: `<link href="css/…">` from index.html and the `/css/…` entries in PAGES are one set
        let html = page_text("/");
        let linked: Vec<String> = html
            .split("href=\"css/")
            .skip(1)
            .map(|t| format!("/css/{}", t.split('"').next().unwrap()))
            .collect();
        let served: Vec<String> = PAGES
            .iter()
            .filter(|e| e.0.starts_with("/css/"))
            .inspect(|e| assert_eq!(e.1, CSS, "type {}", e.0))
            .map(|e| e.0.to_string())
            .collect();
        // then: the order matches too (cascade)
        assert!(!linked.is_empty(), "index.html has no links to css/");
        assert_eq!(
            linked, served,
            "the links in index.html and the PAGES entries diverge"
        );
    }
}

mod index_page {
    use super::*;

    #[tokio::test]
    async fn index_names_every_file_with_the_run_value() {
        // given: all `href` and `src` of the file on disk, without the `data:` icon
        let on_disk = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/web_gui/ui/index.html"
        ))
        .expect("index.html on disk");
        let files = named(&on_disk);
        assert_eq!(files.len(), PAGES.len() - 1, "{files:?}");
        // when
        let (status, content_type, html) = get(&pages_router(), "/").await;
        // then
        assert_eq!((status, content_type.as_str()), (StatusCode::OK, HTML));
        let run = run_value(&html);
        assert_eq!(run.len(), 16, "{run}");
        assert!(run.bytes().all(|b| b.is_ascii_alphanumeric()), "{run}");
        let expected: Vec<_> = files.iter().map(|f| format!("{f}?r={run}")).collect();
        assert_eq!(named(&html), expected);
    }

    #[tokio::test]
    async fn named_files_are_served() {
        let router = pages_router();
        let (_, _, html) = get(&router, "/").await;
        for file in named(&html) {
            let (status, _, body) = get(&router, &format!("/{file}")).await;
            assert_eq!(status, StatusCode::OK, "{file}");
            assert!(!body.is_empty(), "{file}");
        }
    }

    #[tokio::test]
    async fn two_runs_have_different_values() {
        let router = pages_router();
        let (_, _, first) = get(&router, "/").await;
        let (_, _, again) = get(&router, "/").await;
        let (_, _, second) = get(&pages_router(), "/").await;
        assert_eq!(run_value(&first), run_value(&again), "one value per run");
        assert_ne!(run_value(&first), run_value(&second));
    }

    #[tokio::test]
    async fn an_index_that_did_not_inflate_gives_500() {
        assert!(super::super::index_body(b"not gzip", "x").is_none());
        let resp = serve_index(None).await;
        assert_eq!(resp.status(), StatusCode::INTERNAL_SERVER_ERROR);
    }

    /// The values of `href` and `src`, without the `data:` icon.
    fn named(html: &str) -> Vec<String> {
        ["href=\"", "src=\""]
            .iter()
            .flat_map(|attr| html.split(attr).skip(1))
            .map(|rest| rest.split('"').next().unwrap().to_string())
            .filter(|value| !value.starts_with("data:"))
            .collect()
    }

    fn run_value(html: &str) -> String {
        let after = html.split("?r=").nth(1).expect("a file with a value");
        after.split('"').next().unwrap().to_string()
    }

    fn pages_router() -> Router {
        let main = slot_handle(
            "main",
            SnapNode::new(Default::default()),
            config_with_key(None),
        );
        let app = test_app(FakeHost::new(vec![main])).1;
        register(RouteTable::new()).into_router(app)
    }

    async fn get(router: &Router, path: &str) -> (StatusCode, String, String) {
        let req = Request::builder()
            .uri(path)
            .header("host", "127.0.0.1:1")
            .extension(ConnInfo::loopback(1))
            .body(Body::empty())
            .unwrap();
        let resp = router.clone().oneshot(req).await.unwrap();
        let (parts, body) = resp.into_parts();
        let bytes = to_bytes(body, usize::MAX).await.unwrap();
        (
            parts.status,
            parts.headers[header::CONTENT_TYPE]
                .to_str()
                .unwrap()
                .to_string(),
            String::from_utf8_lossy(&bytes).into_owned(),
        )
    }
}

fn page_entry(path: &str) -> (&'static str, &'static str, &'static [u8]) {
    *PAGES
        .iter()
        .find(|e| e.0 == path)
        .unwrap_or_else(|| panic!("PAGES has no entry for {path}"))
}

fn page_text(path: &str) -> String {
    let bytes = inflate_gzip(page_entry(path).2).expect("embedded page inflates");
    String::from_utf8(bytes).expect("embedded page is UTF-8")
}

fn bundle_on_disk() -> String {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/web_gui/ui/bundle/app.js");
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"))
}
