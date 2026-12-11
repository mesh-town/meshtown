//! Tests for `tunnel_item`: the pure rules of the "Virtual network" checkbox.

use super::*;

fn block(enabled: bool, status: &str) -> TrayTunnel {
    TrayTunnel {
        enabled,
        status: status.to_string(),
        error: None,
    }
}

#[test]
fn checked_follows_state() {
    let on = view(Some(&block(true, "on"))).unwrap();
    let off = view(Some(&block(false, "off"))).unwrap();

    assert!(on.checked && on.enabled);
    assert!(!off.checked && off.enabled);
    assert_eq!(
        click_cmd(Some(&block(true, "on"))),
        Some(NodeCmd::SetTunnel(false))
    );
    assert_eq!(
        click_cmd(Some(&block(false, "off"))),
        Some(NodeCmd::SetTunnel(true))
    );
}

#[test]
fn starting_is_checked_clickable_and_says_starting() {
    let v = view(Some(&block(true, "starting"))).unwrap();

    assert!(v.checked && v.enabled);
    assert_eq!(v.text, "Virtual network (starting…)");
}

#[test]
fn on_off_error_are_clickable_with_plain_text() {
    for (enabled, status, checked) in [
        (true, "on", true),
        (false, "off", false),
        (true, "error", false),
    ] {
        let v = view(Some(&block(enabled, status))).unwrap();
        assert!(v.enabled, "{status}");
        assert_eq!(v.text, TUNNEL_TEXT, "{status}");
        assert_eq!(v.checked, checked, "{status}");
    }
}

#[test]
fn no_block_hides_item() {
    assert_eq!(view(None), None);
    assert_eq!(click_cmd(None), None);
}

#[test]
fn error_is_unchecked() {
    for status in ["error", "needs_repair"] {
        let v = view(Some(&block(true, status))).unwrap();
        assert!(!v.checked, "{status}");
    }
    let mut failed = block(true, "error");
    failed.error = Some("no password".to_string());
    let notes = failure_text(Some(&block(true, "starting")), Some(&failed));
    assert_eq!(notes.as_deref(), Some("no password"));
    assert_eq!(failure_text(Some(&failed), Some(&failed)), None);
}

#[test]
fn cmd_sets_tunnel_enabled() {
    let parsed: serde_json::Value = serde_json::from_slice(&body(7, true)).expect("JSON");

    assert_eq!(
        parsed,
        serde_json::json!({"rev": 7, "config": {"tunnel": {"enabled": true}}})
    );
}

#[test]
fn tunnel_item_hidden_when_unavailable() {
    let on = block(true, "on");
    assert_eq!(view_where(false, Some(&on)), None);
    assert_eq!(view_where(true, Some(&on)), view(Some(&on)));
}
