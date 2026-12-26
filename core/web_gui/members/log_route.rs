//! `GET {base}/members/log?id=<full id>`: the log of a member, as text that arrives in parts.

use std::collections::HashMap;

use axum::extract::Query;
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};

use super::routes::member_error;
use crate::web_gui::http::json_err;
use crate::web_gui::routes::parts_body;
use crate::web_gui::routes::slot_param::SlotParam;

pub(super) async fn log_handler(
    SlotParam(slot): SlotParam,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    let id = query.get("id").map(|id| id.trim()).unwrap_or_default();
    if id.is_empty() {
        return json_err(
            StatusCode::BAD_REQUEST,
            "bad_request",
            "field id is required",
        );
    }
    match slot.node.member_log(id.to_string()).await {
        Ok(parts) => (
            StatusCode::OK,
            [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
            parts_body(parts),
        )
            .into_response(),
        Err(e) => member_error(e),
    }
}
