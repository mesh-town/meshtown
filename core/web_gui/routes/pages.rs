//! Static pages of the node: one "path → type → gzip body" table
//! (`PAGES`, bodies gzip-compressed at build time); `register` builds the router routes from it too — a new file in
//! `core/web_gui/ui/` (for example, one more `core/web_gui/ui/css/*.css`) adds only a line here.
//! The index page names each file as `<file>?r=<value>`. The value is new on each start of the node, so a
//! browser does not answer from its cache with a file of an earlier start. The file routes do not read it.

use std::sync::Arc;

use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;

use super::helpers::bad_method;
use super::page_encoding::accepts_gzip;
use super::table::RouteTable;
use crate::gzip::inflate_gzip;

#[cfg(feature = "ui-from-disk")]
#[path = "pages_disk.rs"]
mod disk;
#[cfg(feature = "ui-from-disk")]
pub use disk::set_ui_dir;

#[cfg(test)]
#[path = "pages_tests.rs"]
mod tests;

const HTML: &str = "text/html; charset=utf-8";
const CSS: &str = "text/css; charset=utf-8";
const JS: &str = "text/javascript; charset=utf-8";

/// Embeds a page compressed by `core/build.rs` (`$OUT_DIR/ui/<path>.gz`).
macro_rules! gz {
    ($rel:literal) => {
        include_bytes!(concat!(env!("OUT_DIR"), "/ui/", $rel, ".gz"))
    };
}

/// (URL path, MIME type, gzip-compressed file content). The order of CSS entries is the order of
/// `<link>` in `core/web_gui/ui/index.html` (style cascade); the page is one built Vue module
/// `/bundle/app.js`, which comes last. The build is committed (`make web-build`), so
/// `cargo build` does without Node; `core/build.rs` compresses the files.
pub(super) const PAGES: &[(&str, &str, &[u8])] = &[
    ("/", HTML, gz!("index.html")),
    ("/css/00-base.css", CSS, gz!("css/00-base.css")),
    ("/css/10-shell.css", CSS, gz!("css/10-shell.css")),
    ("/css/20-home.css", CSS, gz!("css/20-home.css")),
    ("/css/30-layout.css", CSS, gz!("css/30-layout.css")),
    ("/css/40-forms.css", CSS, gz!("css/40-forms.css")),
    ("/css/45-ui.css", CSS, gz!("css/45-ui.css")),
    ("/css/50-sections.css", CSS, gz!("css/50-sections.css")),
    ("/css/60-narrow.css", CSS, gz!("css/60-narrow.css")),
    ("/css/65-tv.css", CSS, gz!("css/65-tv.css")),
    ("/css/70-extras.css", CSS, gz!("css/70-extras.css")),
    ("/css/80-nets.css", CSS, gz!("css/80-nets.css")),
    ("/bundle/app.js", JS, gz!("bundle/app.js")),
];

/// Answers with the embedded gzip body when the client accepts gzip, and with the inflated body
/// otherwise; both answers vary on `Accept-Encoding`.
async fn serve_page(
    headers: HeaderMap,
    content_type: &'static str,
    body_gz: &'static [u8],
) -> Response {
    let vary = (header::VARY, "Accept-Encoding");
    if accepts_gzip(&headers) {
        let encoding = (header::CONTENT_ENCODING, "gzip");
        return (
            StatusCode::OK,
            [(header::CONTENT_TYPE, content_type), encoding, vary],
            body_gz,
        )
            .into_response();
    }
    match inflate_gzip(body_gz) {
        Ok(body) => (
            StatusCode::OK,
            [(header::CONTENT_TYPE, content_type), vary],
            body,
        )
            .into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// The index page with `?r=<run>` after each file of `PAGES` that it names.
fn name_files_for_run(html: &str, run: &str) -> String {
    PAGES
        .iter()
        .filter_map(|(path, _, _)| path.strip_prefix('/').filter(|file| !file.is_empty()))
        .fold(html.to_string(), |page, file| {
            page.replace(&format!("\"{file}\""), &format!("\"{file}?r={run}\""))
        })
}

/// The body of `/`, made once from the embedded index. `None` — the embedded body does not inflate.
fn index_body(body_gz: &[u8], run: &str) -> Option<Arc<str>> {
    let bytes = inflate_gzip(body_gz).ok()?;
    let html = String::from_utf8(bytes).ok()?;
    Some(name_files_for_run(&html, run).into())
}

/// Answers `/`. The body is about 1 KB and goes without compression.
async fn serve_index(body: Option<Arc<str>>) -> Response {
    match body {
        Some(body) => (
            StatusCode::OK,
            [(header::CONTENT_TYPE, HTML)],
            body.to_string(),
        )
            .into_response(),
        None => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// Registers the routes of all `PAGES` entries (called from `register_pages`
/// in `mod.rs`); on disallowed methods every path answers `bad_method`,
/// like the other routes of the router.
pub(super) fn register(router: RouteTable) -> RouteTable {
    let run: Arc<str> = format!("{:016x}", rand::random::<u64>()).into();
    #[cfg(feature = "ui-from-disk")]
    if let Some(dir) = disk::ui_dir() {
        return register_disk(router, dir, run);
    }
    let mut router = router;
    for &(path, content_type, body) in PAGES {
        let route = match path {
            "/" => {
                let index = index_body(body, &run);
                get(move || serve_index(index))
            }
            _ => get(move |headers: HeaderMap| serve_page(headers, content_type, body)),
        };
        router = router.route(path, route.fallback(bad_method));
    }
    router
}

/// Same routes as `register`, with the bodies read from `dir` (feature `ui-from-disk`).
#[cfg(feature = "ui-from-disk")]
fn register_disk(router: RouteTable, dir: &'static std::path::Path, run: Arc<str>) -> RouteTable {
    let mut router = router;
    for &(path, content_type, _) in PAGES {
        let route = match path {
            "/" => {
                let run = run.clone();
                get(move || disk::serve_disk_index(dir, run))
            }
            _ => get(move || disk::serve_disk(dir, path, content_type)),
        };
        router = router.route(path, route.fallback(bad_method));
    }
    router
}
