//! Thin wrappers over the chain `request_bytes_without_body` → `exchange` → `reply_from_response`. There is no retry on 401 and
//! no token re-read here — that is the `tray_role` poller's job.

use super::classify::reply_from_response;
use super::paths::{api_path, AUTH_STATUS_PATH, LATEST_RELEASE_PATH, OVERVIEW_PATH};
use super::request::{request_bytes_put, request_bytes_without_body};
use super::transport::{exchange, exchange_within, INVITE_EXCHANGE_TIMEOUT};
use super::types::{ApiError, Reply};
use crate::web_gui::probe::is_status_body;

/// Node state snapshot (`GET /api/state`). A wrapper over `request_bytes_without_body` → exchange →
/// `parse_response` → `reply_from_response`.
pub(crate) async fn get_state(port: u16, token: &str) -> Result<Reply, ApiError> {
    let request = request_bytes_without_body("GET", "/api/state", port, token);
    let (status, body) = exchange(&request, port, token).await?;
    Ok(reply_from_response(status, &body))
}

/// The summary of all networks (`GET /api/overview`). The same chain as `get_state`.
pub(crate) async fn get_overview(port: u16, token: &str) -> Result<Reply, ApiError> {
    let request = request_bytes_without_body("GET", OVERVIEW_PATH, port, token);
    let (status, body) = exchange(&request, port, token).await?;
    Ok(reply_from_response(status, &body))
}

/// Whether a node page answers on the port: the open `GET /api/auth/status`. The request has no token.
pub(crate) async fn node_page_answers(port: u16) -> bool {
    let request = request_bytes_without_body("GET", AUTH_STATUS_PATH, port, "");
    match exchange(&request, port, "").await {
        Ok((200, body)) => is_status_body(&String::from_utf8_lossy(&body)),
        _ => false,
    }
}

/// The tag of the latest release (`GET /api/latest-release`). The same chain as `get_state`.
pub(crate) async fn get_latest_release(port: u16, token: &str) -> Result<Reply, ApiError> {
    let request = request_bytes_without_body("GET", LATEST_RELEASE_PATH, port, token);
    let (status, body) = exchange(&request, port, token).await?;
    Ok(reply_from_response(status, &body))
}

/// Node stop (`POST /api/actions/stop`). The same chain as `get_state`.
pub(crate) async fn post_stop(port: u16, token: &str) -> Result<Reply, ApiError> {
    let request = request_bytes_without_body("POST", "/api/actions/stop", port, token);
    let (status, body) = exchange(&request, port, token).await?;
    Ok(reply_from_response(status, &body))
}

/// The current configuration document (`GET /api/config`). The same chain as `get_state`.
pub(crate) async fn get_config(
    port: u16,
    token: &str,
    slot: Option<&str>,
) -> Result<Reply, ApiError> {
    let request = request_bytes_without_body("GET", &api_path(slot, "config"), port, token);
    let (status, body) = exchange(&request, port, token).await?;
    Ok(reply_from_response(status, &body))
}

/// A new invite from the node (`POST /api/network/invite`). The same chain as `get_config`. The response body
/// carries a secret — the caller extracts the string at once and never formats it anywhere.
pub(crate) async fn post_invite(
    port: u16,
    token: &str,
    slot: Option<&str>,
) -> Result<Reply, ApiError> {
    let path = api_path(slot, "network/invite");
    let request = request_bytes_without_body("POST", &path, port, token);
    let (status, body) = exchange_within(&request, port, token, INVITE_EXCHANGE_TIMEOUT).await?;
    Ok(reply_from_response(status, &body))
}

/// A configuration edit (`PUT /api/config`). `body` is an already serialized document
/// `{"rev": <rev>, "config": {...}}` (the server merges the patch itself, no need to send the full document).
pub(crate) async fn put_config(
    port: u16,
    token: &str,
    slot: Option<&str>,
    body: &[u8],
) -> Result<Reply, ApiError> {
    let request = request_bytes_put(&api_path(slot, "config"), port, token, body);
    let (status, response_body) = exchange(&request, port, token).await?;
    Ok(reply_from_response(status, &response_body))
}

#[cfg(test)]
#[path = "client_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "client_proof_tests.rs"]
mod proof_tests;

#[cfg(test)]
#[path = "client_invite_tests.rs"]
mod invite_tests;
