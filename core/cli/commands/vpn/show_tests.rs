use serde_json::json;

use super::*;

fn config(available: bool, reason: &str) -> Value {
    json!({"config": {"tunnel": {"available": available, "reason": reason}}})
}

#[test]
fn view_adds_availability() {
    let state = json!({"tunnel": {"enabled": true, "status": "on", "iface": "eth0", "error": null, "hold_error": null}});
    let view = view_of(&state, &config(true, ""));
    assert_eq!(view["status"], "on");
    assert_eq!(view["available"], true);
    assert_eq!(lines(&view), ["VPN: on (the node uses eth0)"]);
}

#[test]
fn node_without_block_is_off_and_gives_reason() {
    let view = view_of(&json!({}), &config(false, "This build has no VPN."));
    assert_eq!(view["status"], "off");
    assert_eq!(
        lines(&view),
        ["VPN: off", "Not available: This build has no VPN."]
    );
}

#[test]
fn errors_are_listed() {
    let state = json!({"tunnel": {"enabled": true, "status": "error", "error": "no tun", "hold_error": "wall"}});
    let view = view_of(&state, &config(true, ""));
    assert_eq!(
        lines(&view),
        ["VPN: error", "Error: no tun", "Service error: wall"]
    );
}

#[test]
fn summary_line_shows_on_and_error_only() {
    let on = json!({"tunnel": {"enabled": true, "status": "on"}});
    assert_eq!(summary_line(&on).as_deref(), Some("VPN\ton"));
    let bad = json!({"tunnel": {"enabled": true, "status": "error", "error": "no tun"}});
    assert_eq!(summary_line(&bad).as_deref(), Some("VPN\terror\tno tun"));
    let off = json!({"tunnel": {"enabled": false, "status": "off"}});
    assert_eq!(summary_line(&off), None);
    assert_eq!(summary_line(&json!({"nets": []})), None);
}
