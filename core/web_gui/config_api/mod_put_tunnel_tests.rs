//! `PUT /api/config` and the VPN switch: availability by platform, and a stale `true` in the file.

use super::*;
#[cfg(not(windows))]
use crate::transport::net::NodeSecret;

#[cfg(all(
    feature = "tunnel",
    any(windows, target_os = "macos", target_os = "linux")
))]
#[test]
fn put_tunnel_enabled_is_taken() {
    if !crate::config::config_file::fields::tunnel_available() {
        return; // a Linux host without systemd, or a Flatpak sandbox
    }
    let dir = temp_dir();
    let mut state = new_state(&dir);
    let node = StubNode::new();
    let rev = state.file_report.rev;
    let body = put_body(rev, serde_json::json!({"tunnel": {"enabled": true}}));
    let (status, _) = body_json(state.put(&body, &node));
    assert_eq!(status, StatusCode::OK);
    assert!(state.file_settings.process.tunnel_enabled);
    cleanup(&dir);
}

#[cfg(all(
    not(feature = "tunnel"),
    any(windows, target_os = "macos", target_os = "linux")
))]
#[test]
fn put_tunnel_enabled_is_not_available() {
    let dir = temp_dir();
    let mut state = new_state(&dir);
    let node = StubNode::new();
    let rev = state.file_report.rev;
    let body = put_body(rev, serde_json::json!({"tunnel": {"enabled": true}}));
    let resp = state.put(&body, &node);
    let (status, v) = body_json(resp);
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(v["error"], "not_available");
    // The text does not mention TUN or a module number.
    assert_eq!(
        v["message"], "The virtual network is not available in this build or on this system",
        "the refusal text must not mention the TUN module, {v:?}"
    );
    cleanup(&dir);
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
#[test]
fn put_tunnel_enabled_refused_elsewhere() {
    let dir = temp_dir();
    let mut state = new_state(&dir);
    let node = StubNode::new();
    let rev = state.file_report.rev;
    let body = put_body(rev, serde_json::json!({"tunnel": {"enabled": true}}));
    let (status, v) = body_json(state.put(&body, &node));
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(v["error"], "not_available");
    assert_eq!(
        v["message"],
        "The virtual network is available on Windows, macOS and Linux only"
    );
    assert!(!state.file_settings.process.tunnel_enabled);
    cleanup(&dir);
}

#[test]
fn tunnel_available_on_desktop_systems() {
    let dir = temp_dir();
    let state = new_state(&dir);
    let body = state.config_get_body();
    let tunnel = &body["config"]["tunnel"];
    assert_eq!(
        tunnel["available"],
        crate::config::config_file::fields::tunnel_available(),
        "{tunnel:?}"
    );
    if !cfg!(any(windows, target_os = "macos", target_os = "linux")) {
        assert_eq!(
            tunnel["reason"],
            "The virtual network is available on Windows, macOS and Linux only"
        );
    }
    cleanup(&dir);
}

/// Page state over a file in which `tunnel.enabled` is already `true`.
#[cfg(not(windows))]
fn new_state_with_tunnel_on(dir: &Path) -> ConfigState {
    let settings = Settings {
        process: crate::config::config_file::ProcessSettings {
            tunnel_enabled: true,
            ..Settings::default().process
        },
        ..Settings::default()
    };
    let secret = NodeSecret::from_bytes(&[7u8; 32]);
    config_file::save_with_floor(&dir.join("config.json"), None, 0, 0, &secret, &settings)
        .expect("write a file with tunnel.enabled");
    new_state(dir)
}

#[cfg(not(windows))]
#[test]
fn stale_tunnel_enabled_does_not_block_other_fields() {
    // given: a file left with tunnel.enabled = true
    let dir = temp_dir();
    let mut state = new_state_with_tunnel_on(&dir);
    assert!(state.file_settings.process.tunnel_enabled);
    let node = StubNode::new();
    let rev = state.file_report.rev;
    // when: another setting is saved
    let body = put_body(rev, serde_json::json!({"node": {"name": "x"}}));
    let (status, v) = body_json(state.put(&body, &node));
    // then: the save goes through and the stale value stays
    assert_eq!(status, StatusCode::OK, "{v:?}");
    assert!(state.file_settings.process.tunnel_enabled);
    cleanup(&dir);
}

#[cfg(all(
    feature = "tunnel",
    any(windows, target_os = "macos", target_os = "linux")
))]
#[test]
fn put_tunnel_enabled_true_again_reaches_the_node() {
    if !crate::config::config_file::fields::tunnel_available() {
        return;
    }
    let dir = temp_dir();
    let mut state = new_state(&dir);
    let node = StubNode::new();
    let on = |state: &ConfigState| {
        put_body(
            state.file_report.rev,
            serde_json::json!({"tunnel": {"enabled": true}}),
        )
    };
    assert_eq!(body_json(state.put(&on(&state), &node)).0, StatusCode::OK);
    assert_eq!(body_json(state.put(&on(&state), &node)).0, StatusCode::OK);
    let applied = node.applied.lock().unwrap().clone();
    assert_eq!(
        applied,
        vec![vec!["tunnel.enabled"], vec!["tunnel.enabled"]]
    );
    cleanup(&dir);
}

#[test]
fn put_unchanged_other_field_is_not_applied() {
    let dir = temp_dir();
    let mut state = new_state(&dir);
    let node = StubNode::new();
    let same = state.file_settings.net.checks_enabled;
    let body = put_body(
        state.file_report.rev,
        serde_json::json!({"checks": {"enabled": same}}),
    );
    assert_eq!(body_json(state.put(&body, &node)).0, StatusCode::OK);
    assert!(node.applied.lock().unwrap().is_empty());
    cleanup(&dir);
}
