//! `GET /api/browser-probe?id=<32 hex>`: whether the proxy has seen the browser probe request
//! `http://meshtown/_probe/<id>`. A page that sends that request learns if its browser uses the proxy.

use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::json;

use crate::proxy::mesh::probe::is_probe_id;
use crate::web_gui::http::{json_err, query_param};
use crate::web_gui::App;

pub(super) async fn probe_handler(State(app): State<Arc<App>>, uri: axum::http::Uri) -> Response {
    let Some(id) = query_param(&uri, "id").filter(|id| is_probe_id(id)) else {
        return json_err(
            StatusCode::BAD_REQUEST,
            "bad_probe",
            "id must be 32 lower-case hex characters",
        );
    };
    let seen = app.host.browser_probe_seen(&id);
    (StatusCode::OK, axum::Json(json!({ "seen": seen }))).into_response()
}
