//! `GET /api/auth/proof`: the node shows that it knows the page token. No sign-in is necessary.
//! A page that is about to release its port refuses.

use std::net::SocketAddr;
use std::sync::Arc;

use axum::extract::{Extension, State};
use axum::http::{StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use serde_json::json;

use crate::node::output::NET_NAME;
use crate::web_gui::http::{json_err, ConnInfo};
use crate::web_gui::{page_proof, App};

pub(in crate::web_gui::routes) async fn proof_handler(
    State(app): State<Arc<App>>,
    Extension(conn): Extension<ConnInfo>,
    uri: Uri,
) -> Response {
    if app.shared.is_closing() {
        let text = format!("{NET_NAME} is stopping");
        return json_err(StatusCode::SERVICE_UNAVAILABLE, "stopping", &text);
    }
    let Some(nonce) = only_nonce(uri.query().unwrap_or("")) else {
        return json_err(
            StatusCode::BAD_REQUEST,
            "bad_request",
            "one nonce of 64 characters 0-9a-f is required",
        );
    };
    let address = SocketAddr::new(conn.local.ip().to_canonical(), conn.local.port());
    let proof = page_proof::proof(&app.shared.token(), address, nonce);
    (StatusCode::OK, axum::Json(json!({ "proof": proof }))).into_response()
}

/// The value of the parameter `nonce`: there is one, and it has the correct form.
fn only_nonce(query: &str) -> Option<&str> {
    let mut values = query.split('&').filter_map(|p| p.strip_prefix("nonce="));
    let first = values.next()?;
    let single = values.next().is_none();
    (single && page_proof::is_nonce(first)).then_some(first)
}
