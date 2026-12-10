//! `POST /api/exit-internal/check`, body `{"entries":[...]}`: the sites of the entered list that have a private
//! address no range of the list covers. The page shows the answer as a hint after the list is saved.

use axum::body::Bytes;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::json;

use crate::exit::internal_net::InternalNet;
use crate::web_gui::http::json_err;

#[derive(Deserialize)]
struct CheckRequest {
    entries: Vec<String>,
}

pub(super) async fn check_handler(body: Bytes) -> Response {
    let Ok(request) = serde_json::from_slice::<CheckRequest>(&body) else {
        return json_err(
            StatusCode::BAD_REQUEST,
            "bad_request",
            "body must be {\"entries\":[...]}",
        );
    };
    let uncovered = InternalNet::default().uncovered(&request.entries).await;
    (
        StatusCode::OK,
        axum::Json(json!({ "uncovered": uncovered })),
    )
        .into_response()
}
