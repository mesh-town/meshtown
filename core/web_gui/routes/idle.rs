//! `POST /api/idle`: the application that runs the node tells it that nobody uses the node now.

use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::{json, Value};

use super::helpers::body_obj;
use crate::web_gui::http::json_err;
use crate::web_gui::App;

/// `POST /api/idle {idle}`: 200 `{idle}`; no `idle` bool 400 `bad_request`.
pub(super) async fn idle_handler(State(app): State<Arc<App>>, body: Bytes) -> Response {
    let map = match body_obj(&body) {
        Ok(m) => m,
        Err(resp) => return resp,
    };
    let Some(on) = map.get("idle").and_then(Value::as_bool) else {
        return json_err(
            StatusCode::BAD_REQUEST,
            "bad_request",
            "field idle must be true or false",
        );
    };
    app.host.set_idle(on);
    (StatusCode::OK, axum::Json(json!({ "idle": on }))).into_response()
}

#[cfg(test)]
#[path = "idle_tests.rs"]
mod tests;
