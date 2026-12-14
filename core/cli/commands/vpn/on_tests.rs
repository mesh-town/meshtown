use serde_json::json;

use super::*;

fn state(status: &str) -> Value {
    json!({"node": {"version": "1.0.0"}, "tunnel": {"enabled": true, "status": status, "iface": null}})
}

fn config(tunnel: Value) -> Value {
    json!({"config": {"tunnel": tunnel}, "read_only": []})
}

#[test]
fn facts_read_real_replies() {
    let tunnel = json!({"available": true, "reason": "", "apps_mode": "all", "apps": []});
    let facts = facts_of(&state("off"), &config(tunnel));
    assert_eq!(facts.version, "1.0.0");
    assert!(facts.available && !facts.no_apps);
    assert_eq!(facts.status, "off");

    let tunnel = json!({"available": false, "reason": "needs systemd", "apps_mode": "selected", "apps": ["a"]});
    let facts = facts_of(&state("error"), &config(tunnel));
    assert!(!facts.available && !facts.no_apps);
    assert_eq!(facts.reason, "needs systemd");
    assert_eq!(facts.status, "error");

    let tunnel = json!({"available": true, "apps_mode": "selected", "apps": []});
    assert!(facts_of(&state("off"), &config(tunnel)).no_apps);
    let tunnel = json!({"available": true, "apps_mode": "selected"});
    assert!(facts_of(&state("off"), &config(tunnel)).no_apps);
}
