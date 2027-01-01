//! Development only (feature `ui-from-disk`): serves the `PAGES` bodies from a directory on disk.
//! The file path comes from the `PAGES` table, never from the request. Each request reads the file again,
//! so an edit shows up at once. The bodies are not compressed.

use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};

#[cfg(test)]
#[path = "pages_disk_tests.rs"]
mod tests;

static UI_DIR: OnceLock<PathBuf> = OnceLock::new();

/// Sets the directory the pages are read from. Call it once, before the page starts.
/// Returns `false` when a directory is already set.
pub fn set_ui_dir(dir: PathBuf) -> bool {
    UI_DIR.set(dir).is_ok()
}

pub(super) fn ui_dir() -> Option<&'static Path> {
    UI_DIR.get().map(PathBuf::as_path)
}

/// The file of a `PAGES` URL path, relative to the directory: `/` is `index.html`, the rest drops the slash.
fn file_of(url_path: &str) -> &str {
    match url_path {
        "/" => "index.html",
        other => other.trim_start_matches('/'),
    }
}

/// Reads the index on each call and names its files with the value of this start; a missing file answers 404.
pub(super) async fn serve_disk_index(dir: &'static Path, run: Arc<str>) -> Response {
    match tokio::fs::read_to_string(dir.join(file_of("/"))).await {
        Ok(html) => super::serve_index(Some(super::name_files_for_run(&html, &run).into())).await,
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

/// Reads the page file on each call; a missing file answers 404.
pub(super) async fn serve_disk(
    dir: &'static Path,
    url_path: &'static str,
    content_type: &'static str,
) -> Response {
    let file = dir.join(file_of(url_path));
    match tokio::fs::read(&file).await {
        Ok(body) => (StatusCode::OK, [(header::CONTENT_TYPE, content_type)], body).into_response(),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}
