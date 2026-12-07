//! `GET /api/apps/installed`: the applications installed on this computer, for the app picker. macOS and Linux list
//! some; elsewhere (and in builds without the `tunnel` feature) the list is empty.

use axum::response::{IntoResponse, Response};
use serde_json::{json, Value};

pub(super) async fn installed_handler() -> Response {
    // A few small directory listings: cheap enough to run on the handler's task.
    axum::Json(json!({ "apps": installed_value() })).into_response()
}

#[cfg(feature = "tunnel")]
fn installed_value() -> Value {
    use crate::tunnel::apps::{default_roots, installed_apps};
    let apps = installed_apps(&default_roots());
    let rows = apps
        .iter()
        .map(|a| json!({"name": a.name, "path": a.path.to_string_lossy()}));
    Value::Array(rows.collect())
}

#[cfg(not(feature = "tunnel"))]
fn installed_value() -> Value {
    json!([])
}
