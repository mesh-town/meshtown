//! `GET /api/latest-release`: the tag of the latest GitHub release, for the tray. The answer comes from the cache at
//! once: `{"tag": "<tag>"}`, or `{"tag": null}` while no tag is known. The node asks GitHub only from here.

use std::sync::Arc;
use std::time::Instant;

use axum::extract::State;
use axum::response::{IntoResponse, Response};
use serde_json::json;

use crate::web_gui::App;

pub(super) async fn latest_release_handler(State(app): State<Arc<App>>) -> Response {
    let tag = app.shared.release.answer(Instant::now());
    axum::Json(json!({ "tag": tag })).into_response()
}
