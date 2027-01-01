//! Open invites of a network: the list, the edit of an invite's "for whom" note and the revocation (admins only;
//! the node decides).
//! Routes: `GET {base}/network/invites`, `POST {base}/network/invites/label` with `{"hash", "for"}`,
//! `POST {base}/network/invites/revoke` with `{"hash"}`,
//! `POST {base}/network/invites/text` with `{"hash"}` (the kept strings of an own open invite).

use axum::body::Bytes;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use serde_json::{Map, Value};

use super::helpers::{action_error, bad_method, body_obj};
use super::peers::check_label;
use super::slot_param::SlotParam;
use super::table::RouteTable;
use crate::web_gui::http::json_err;
use crate::web_gui::invite_qr;
use crate::web_gui::{InvitesReply, MemberError};

/// Length of the invite hash in hex characters.
const HASH_HEX_CHARS: usize = 64;

pub(super) fn register_invites(router: RouteTable, base: &str) -> RouteTable {
    router
        .route(
            &format!("{base}/network/invites"),
            get(list_handler).fallback(bad_method),
        )
        .route(
            &format!("{base}/network/invites/label"),
            post(label_handler).fallback(bad_method),
        )
        .route(
            &format!("{base}/network/invites/revoke"),
            post(revoke_handler).fallback(bad_method),
        )
        .route(
            &format!("{base}/network/invites/text"),
            post(text_handler).fallback(bad_method),
        )
}

/// The list or edit reply; a refusal is 409 with its code.
fn reply(result: Result<InvitesReply, MemberError>) -> Response {
    match result {
        Ok(body) => (StatusCode::OK, axum::Json(body)).into_response(),
        Err(e) => refusal(e),
    }
}

fn refusal(e: MemberError) -> Response {
    match e {
        MemberError::Action(e) => action_error(e),
        MemberError::Refused { code, message } => json_err(StatusCode::CONFLICT, code, &message),
    }
}

/// The strings of one open invite: the full one and the QR picture drawn from the short one. The only place
/// the secret leaves the node besides the invite route itself; never logged.
async fn text_handler(SlotParam(slot): SlotParam, bytes: Bytes) -> Response {
    let Ok(map) = body_obj(&bytes) else {
        return bad_request("body must be a JSON object");
    };
    let hash = match hash_of(&map) {
        Ok(h) => h,
        Err(resp) => return resp,
    };
    match slot.node.invite_text(hash).await {
        Ok(t) => {
            let body = invite_qr::with_qr(serde_json::json!({"invite": t.text}), &t.qr_text);
            (StatusCode::OK, axum::Json(body)).into_response()
        }
        Err(e) => refusal(e),
    }
}

async fn list_handler(SlotParam(slot): SlotParam) -> Response {
    reply(slot.node.open_invites().await)
}

async fn label_handler(SlotParam(slot): SlotParam, bytes: Bytes) -> Response {
    let Ok(map) = body_obj(&bytes) else {
        return bad_request("body must be a JSON object");
    };
    let hash = match hash_of(&map) {
        Ok(h) => h,
        Err(resp) => return resp,
    };
    match label_of(&map) {
        Ok(label) => reply(slot.node.relabel_invite(hash, label).await),
        Err(resp) => resp,
    }
}

async fn revoke_handler(SlotParam(slot): SlotParam, bytes: Bytes) -> Response {
    let Ok(map) = body_obj(&bytes) else {
        return bad_request("body must be a JSON object");
    };
    match hash_of(&map) {
        Ok(hash) => reply(slot.node.revoke_invite(hash).await),
        Err(resp) => resp,
    }
}

/// The `hash` field: 64 hex characters, lowercased.
fn hash_of(map: &Map<String, Value>) -> Result<String, Response> {
    match map.get("hash") {
        Some(Value::String(h)) if is_hash(h.trim()) => Ok(h.trim().to_ascii_lowercase()),
        _ => Err(bad_request("field hash must be 64 hex characters")),
    }
}

fn is_hash(text: &str) -> bool {
    text.len() == HASH_HEX_CHARS && text.bytes().all(|b| b.is_ascii_hexdigit())
}

/// The `for` field: absent, `null` or blank clears the note; a non-string is a `bad_request`.
fn label_of(map: &Map<String, Value>) -> Result<Option<String>, Response> {
    match map.get("for") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) => check_label(text).map_err(action_error),
        Some(_) => Err(bad_request("field for must be a string")),
    }
}

fn bad_request(message: &str) -> Response {
    json_err(StatusCode::BAD_REQUEST, "bad_request", message)
}

#[cfg(test)]
#[path = "invites_tests.rs"]
mod tests;
