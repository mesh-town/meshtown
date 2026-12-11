//! `PUT /api/config` of a field pinned by a start flag: the node saves it and lists it in `pinned_by_flag`, not in
//! `restart_pending`. The harness is from `mod_tests.rs` via `use super::*;`.

use super::super::state::PINNED_TEXT;
use super::*;

fn pinned_state(dir: &Path, paths: Vec<&'static str>) -> ConfigState {
    let mut state = new_state(dir);
    state.cli_override_paths = paths;
    state
}

/// The opposite of the saved boolean at `path`.
fn flipped(state: &ConfigState, path: &str) -> Value {
    let doc = state.config_doc_of(&state.file_settings);
    let now = super::super::support::get_path(&doc, path).and_then(Value::as_bool);
    Value::Bool(!now.unwrap())
}

fn put_one(state: &mut ConfigState, head: &str, tail: &str, value: Value) -> (StatusCode, Value) {
    let config = serde_json::json!({ head: { tail: value } });
    let body = put_body(state.file_report.rev, config);
    body_json(state.put(&body, &StubNode::new()))
}

fn pinned_entry(path: &str) -> Value {
    serde_json::json!([{"path": path, "message": PINNED_TEXT}])
}

fn pending_has(v: &Value, path: &str) -> bool {
    v["restart_pending"]
        .as_array()
        .unwrap()
        .contains(&Value::String(path.to_string()))
}

#[test]
fn put_pinned_field_is_saved_and_marked() {
    // given
    let dir = temp_dir();
    let mut state = pinned_state(&dir, vec!["exit.enabled"]);
    let flip = flipped(&state, "exit.enabled");
    // when
    let (status, v) = put_one(&mut state, "exit", "enabled", flip.clone());
    // then
    assert_eq!(status, StatusCode::OK, "body: {v}");
    assert!(v["changed"]
        .as_array()
        .unwrap()
        .contains(&Value::String("exit.enabled".into())));
    assert_eq!(
        state.config_doc_of(&state.file_settings)["exit"]["enabled"],
        flip
    );
    assert!(!pending_has(&v, "exit.enabled"));
    assert_eq!(v["pinned_by_flag"], pinned_entry("exit.enabled"));
    cleanup(&dir);
}

#[test]
fn put_unchanged_pinned_field_is_not_marked() {
    // given
    let dir = temp_dir();
    let mut state = pinned_state(&dir, vec!["exit.enabled"]);
    // when
    let (status, v) = put_one(&mut state, "checks", "interval_sec", 777.into());
    // then
    assert_eq!(status, StatusCode::OK, "body: {v}");
    assert_eq!(v["pinned_by_flag"], serde_json::json!([]));
    cleanup(&dir);
}

#[test]
fn put_back_to_the_start_value_clears_the_mark() {
    // given
    let dir = temp_dir();
    let mut state = pinned_state(&dir, vec!["exit.enabled"]);
    let start = state.config_doc_of(&state.file_settings)["exit"]["enabled"].clone();
    let flip = flipped(&state, "exit.enabled");
    let (_, first) = put_one(&mut state, "exit", "enabled", flip);
    // when
    let (status, second) = put_one(&mut state, "exit", "enabled", start);
    // then
    assert_eq!(first["pinned_by_flag"], pinned_entry("exit.enabled"));
    assert_eq!(status, StatusCode::OK, "body: {second}");
    assert_eq!(second["pinned_by_flag"], serde_json::json!([]));
    cleanup(&dir);
}

#[test]
fn put_pinned_restart_field_goes_only_to_the_pinned_list() {
    // given: `socks.access` needs a restart, and a flag pins it
    let dir = temp_dir();
    let mut state = pinned_state(&dir, vec!["socks.access"]);
    // when
    let (status, v) = put_one(&mut state, "socks", "access", "localnet".into());
    // then
    assert_eq!(status, StatusCode::OK, "body: {v}");
    assert_eq!(v["pinned_by_flag"], pinned_entry("socks.access"));
    assert!(!pending_has(&v, "socks.access"));
    cleanup(&dir);
}

#[test]
fn put_unpinned_restart_field_stays_pending() {
    // given: the same field without a flag
    let dir = temp_dir();
    let mut state = new_state(&dir);
    // when
    let (status, v) = put_one(&mut state, "socks", "access", "localnet".into());
    // then
    assert_eq!(status, StatusCode::OK, "body: {v}");
    assert!(pending_has(&v, "socks.access"));
    assert_eq!(v["pinned_by_flag"], serde_json::json!([]));
    cleanup(&dir);
}

#[test]
fn put_ignores_flag_pinned_socks_when_the_proxy_is_off_by_flag() {
    // given: `--no-socks` and a pinned port
    let dir = temp_dir();
    let mut state = pinned_state(&dir, vec!["socks.port"]);
    state.proxy_off_by_flag = true;
    let port = state.file_settings.process.socks_port;
    // when
    let (status, v) = put_one(&mut state, "socks", "port", (port + 1).into());
    // then
    assert_eq!(status, StatusCode::OK, "body: {v}");
    assert_eq!(v["pinned_by_flag"], serde_json::json!([]));
    assert!(!pending_has(&v, "socks.port"));
    cleanup(&dir);
}
