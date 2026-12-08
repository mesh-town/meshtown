//! The tunnel in the page: the `tunnel` block of `/api/state` and `/api/overview`, and `POST /api/tunnel/repair`. Builds without the
//! `tunnel` feature have neither (the block is absent, the route answers 404).

use axum::http::StatusCode;
#[cfg(feature = "tunnel")]
use axum::response::IntoResponse;
use axum::response::Response;
#[cfg(feature = "tunnel")]
use serde_json::json;
use serde_json::Value;

use crate::web_gui::http::json_err;

/// Adds the `tunnel` block of the process's tunnel control to the state; nothing when there is none.
pub(super) fn apply_tunnel(value: &mut Value) {
    #[cfg(feature = "tunnel")]
    {
        let handle = crate::node::node_ctl::tunnel_handle();
        let status = handle.map(|h| (h.status(), h.desired()));
        apply_status(value, status.as_ref().map(|(s, on)| (s, *on)));
        let refusal = handle.and_then(|h| h.hold_error());
        if let Some(block) = value.get_mut("tunnel").and_then(|t| t.as_object_mut()) {
            block.insert("hold_error".into(), json!(refusal));
        }
    }
    #[cfg(not(feature = "tunnel"))]
    let _ = value;
}

#[cfg(feature = "tunnel")]
pub(super) fn apply_status(
    value: &mut Value,
    status: Option<(&crate::node::node_ctl::TunnelStatus, bool)>,
) {
    let (Some((status, enabled)), Some(obj)) = (status, value.as_object_mut()) else {
        return;
    };
    obj.insert("tunnel".into(), status.block(enabled));
}

/// `POST /api/tunnel/repair`: puts back what a dead helper left (asks for administrator rights); 200 when done.
pub(super) async fn repair_handler() -> Response {
    #[cfg(feature = "tunnel")]
    if let Some(tunnel) = crate::node::node_ctl::tunnel_handle() {
        return match tunnel.repair().await {
            Ok(()) => (StatusCode::OK, axum::Json(json!({"repaired": true}))).into_response(),
            Err(why) => json_err(StatusCode::CONFLICT, "repair_failed", &why),
        };
    }
    json_err(
        StatusCode::NOT_FOUND,
        "not_found",
        "the tunnel is not available",
    )
}
