//! Phone keys of the Shadowsocks server: the state, a new key with its link and QR code, the link of a
//! key that exists, the town access of a key, and the removal of a key. The pre-shared key leaves the node only inside a link.
//! Routes: `GET /api/shadowsocks`, `POST|DELETE /api/shadowsocks/keys`, `POST /api/shadowsocks/keys/link`,
//! `POST /api/shadowsocks/keys/member`.

use std::path::Path;
use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use serde_json::{json, Value};

use super::helpers::{bad_method, body_obj};
use crate::shadowsocks::{add_key, phone_link, read_keys, remove_key, set_member, SsKey};
use crate::web_gui::http::json_err;
use crate::web_gui::invite_qr::text_qr_svg;
use crate::web_gui::App;

pub(super) fn register_shadowsocks(router: Router<Arc<App>>) -> Router<Arc<App>> {
    router
        .route("/api/shadowsocks", get(state_handler).fallback(bad_method))
        .route(
            "/api/shadowsocks/keys",
            post(add_handler)
                .delete(remove_handler)
                .fallback(bad_method),
        )
        .route(
            "/api/shadowsocks/keys/link",
            post(link_handler).fallback(bad_method),
        )
        .route(
            "/api/shadowsocks/keys/member",
            post(member_handler).fallback(bad_method),
        )
}

/// The settings of the main slot that the phone link needs.
struct Settings {
    enabled: bool,
    port: u16,
    endpoint: String,
    socks_enabled: bool,
}

fn settings(app: &App) -> Settings {
    let slot = app.host.main_slot();
    let cfg = slot.config.lock().unwrap_or_else(|e| e.into_inner());
    let process = &cfg.file_settings.process;
    Settings {
        enabled: process.shadowsocks_enabled,
        port: process.shadowsocks_port,
        endpoint: process.shadowsocks_endpoint.clone(),
        socks_enabled: process.socks_enabled,
    }
}

fn key_dir(app: &App) -> Result<&Path, Response> {
    let none = || {
        json_err(
            StatusCode::CONFLICT,
            "no_storage",
            "nowhere to keep the keys",
        )
    };
    app.token_dir.as_deref().ok_or_else(none)
}

/// The name of the key from the body.
fn name_of(bytes: &[u8]) -> Result<String, Response> {
    let map = body_obj(bytes)?;
    match map.get("name") {
        Some(Value::String(s)) if !s.trim().is_empty() => Ok(s.trim().to_string()),
        _ => Err(bad_request("field name is required")),
    }
}

fn bad_request(message: &str) -> Response {
    json_err(StatusCode::BAD_REQUEST, "bad_request", message)
}

fn no_key() -> Response {
    json_err(StatusCode::NOT_FOUND, "no_key", "no key with this name")
}

/// The refusal for an error text of the key store. The text of the file never goes into the reply.
fn store_error(why: &str) -> Response {
    let (status, code, message) = if why.contains("already used") {
        (
            StatusCode::CONFLICT,
            "name_used",
            "the name is already used",
        )
    } else if why.contains("limit of") {
        (
            StatusCode::CONFLICT,
            "key_limit",
            "the limit of keys is reached",
        )
    } else if why.starts_with("the name must") {
        (StatusCode::BAD_REQUEST, "bad_request", why)
    } else {
        let message = "key file kept as it was";
        (StatusCode::INTERNAL_SERVER_ERROR, "key_file", message)
    };
    json_err(status, code, message)
}

fn key_body(key: &SsKey, endpoint: &str) -> Value {
    let link = phone_link(key, endpoint);
    let qr = link.as_deref().and_then(text_qr_svg);
    json!({"name": key.name, "link": link, "qr": qr})
}

fn ok(body: Value) -> Response {
    (StatusCode::OK, axum::Json(body)).into_response()
}

async fn state_handler(State(app): State<Arc<App>>) -> Response {
    let s = settings(&app);
    let keys = match app.token_dir.as_deref() {
        Some(dir) => read_keys(dir),
        None => Ok(Vec::new()),
    };
    let rows = |list: Vec<SsKey>| {
        let row =
            |k: SsKey| json!({"name": k.name, "created_at": k.created_at, "member": k.member});
        list.into_iter().map(row).collect::<Vec<_>>()
    };
    match keys {
        Ok(list) => ok(json!({
            "enabled": s.enabled, "port": s.port, "endpoint": s.endpoint,
            "socks_enabled": s.socks_enabled, "keys": rows(list),
        })),
        Err(why) => store_error(&why),
    }
}

async fn add_handler(State(app): State<Arc<App>>, bytes: Bytes) -> Response {
    let name = match name_of(&bytes) {
        Ok(n) => n,
        Err(resp) => return resp,
    };
    let dir = match key_dir(&app) {
        Ok(d) => d,
        Err(resp) => return resp,
    };
    match add_key(dir, &name) {
        Ok(key) => ok(key_body(&key, &settings(&app).endpoint)),
        Err(why) => store_error(&why),
    }
}

async fn link_handler(State(app): State<Arc<App>>, bytes: Bytes) -> Response {
    let name = match name_of(&bytes) {
        Ok(n) => n,
        Err(resp) => return resp,
    };
    let dir = match key_dir(&app) {
        Ok(d) => d,
        Err(resp) => return resp,
    };
    match read_keys(dir) {
        Ok(list) => match list.iter().find(|k| k.name == name) {
            Some(key) => ok(key_body(key, &settings(&app).endpoint)),
            None => no_key(),
        },
        Err(why) => store_error(&why),
    }
}

async fn member_handler(State(app): State<Arc<App>>, bytes: Bytes) -> Response {
    let name = match name_of(&bytes) {
        Ok(n) => n,
        Err(resp) => return resp,
    };
    let on = match body_obj(&bytes).map(|map| map.get("member").cloned()) {
        Ok(Some(Value::Bool(on))) => on,
        Ok(_) => return bad_request("field member must be true or false"),
        Err(resp) => return resp,
    };
    let dir = match key_dir(&app) {
        Ok(d) => d,
        Err(resp) => return resp,
    };
    match set_member(dir, &name, on) {
        Ok(true) => ok(json!({"name": name, "member": on})),
        Ok(false) => no_key(),
        Err(why) => store_error(&why),
    }
}

async fn remove_handler(State(app): State<Arc<App>>, bytes: Bytes) -> Response {
    let name = match name_of(&bytes) {
        Ok(n) => n,
        Err(resp) => return resp,
    };
    let dir = match key_dir(&app) {
        Ok(d) => d,
        Err(resp) => return resp,
    };
    match remove_key(dir, &name) {
        Ok(true) => ok(json!({"removed": true})),
        Ok(false) => no_key(),
        Err(why) => store_error(&why),
    }
}

#[cfg(test)]
#[path = "shadowsocks_tests.rs"]
mod tests;
