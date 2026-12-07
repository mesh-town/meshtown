//! Shared constants and small `config_api` helpers: unavailability reasons, descent along a
//! path in JSON, wrapping a response in `Response`.

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::Value;

use crate::config::config_file::fields;

pub(crate) const AUTOSTART_REASON: &str = "Available only in the desktop app with the tray icon";
const TUNNEL_REASON_OS: &str = "The virtual network is available on Windows, macOS and Linux only";
const TUNNEL_REASON_BUILD: &str =
    "The virtual network is not available in this build or on this system";

/// Why the VPN mode is unavailable here (shown in the `tunnel` block and for a refused switch-on); empty when it
/// is available.
pub(crate) fn tunnel_reason() -> &'static str {
    match (
        fields::tunnel_available(),
        cfg!(any(windows, target_os = "macos", target_os = "linux")),
    ) {
        (true, _) => "",
        (false, false) => TUNNEL_REASON_OS,
        (false, true) => TUNNEL_REASON_BUILD,
    }
}

/// Descent along path parts via `Value::get`.
pub(super) fn get_path<'v>(doc: &'v Value, path: &str) -> Option<&'v Value> {
    let mut cur = doc;
    for part in path.split('.') {
        cur = cur.get(part)?;
    }
    Some(cur)
}

pub(super) fn field_entry(path: &str, message: &str) -> Value {
    serde_json::json!({"path": path, "message": message})
}

pub(super) fn json_response(status: StatusCode, body: Value) -> Response {
    (status, axum::Json(body)).into_response()
}
