//! `PUT /api/config` for `ports.devices`: live application and the refusal of a pair used twice. The harness
//! is from `mod_tests.rs` via `use super::*;`.

use super::*;

fn device(port: u16, proto: &str) -> serde_json::Value {
    serde_json::json!({"port": port, "proto": proto, "name": "cam", "address": "192.168.1.50:80", "for": "all"})
}

fn port(port: u16, proto: &str) -> serde_json::Value {
    serde_json::json!({"port": port, "proto": proto, "name": "web", "for": "all"})
}

#[test]
fn put_ports_devices_applies_live() {
    // given: a PUT with a valid `ports.devices`
    let dir = temp_dir();
    let mut state = new_state(&dir);
    let node = StubNode::new();
    let body = put_body(
        state.file_report.rev,
        serde_json::json!({"ports": {"devices": [device(8080, "tcp")]}}),
    );

    // when: the state takes it / then: 200, a live path, no restart
    let (status, v) = body_json(state.put(&body, &node));
    assert_eq!(status, StatusCode::OK);
    assert!(v["changed"]
        .as_array()
        .unwrap()
        .iter()
        .any(|p| p == "ports.devices"));
    assert!(!state.pending_restart_paths().contains(&"ports.devices"));
    assert_eq!(state.file_settings.net.ports_devices.len(), 1);
    assert_eq!(
        node.applied.lock().unwrap()[0],
        vec!["ports.devices".to_string()]
    );
    cleanup(&dir);
}

#[test]
fn device_on_published_port_is_422() {
    // given: a PUT with a port and a device on the same protocol and port
    let dir = temp_dir();
    let mut state = new_state(&dir);
    let node = StubNode::new();
    let body = put_body(
        state.file_report.rev,
        serde_json::json!({"ports": {
            "published": [port(8080, "tcp")],
            "devices": [device(8080, "tcp")],
        }}),
    );

    // then: 422 `invalid` with a `ports.devices` entry, nothing applied or written
    let (status, v) = body_json(state.put(&body, &node));
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(v["error"], "invalid");
    let fields = v["fields"].as_array().unwrap();
    assert!(fields.iter().any(|f| f["path"] == "ports.devices"));
    assert!(node.applied.lock().unwrap().is_empty());
    assert!(state.file_settings.net.ports_devices.is_empty());
    cleanup(&dir);
}

#[test]
fn device_with_another_protocol_than_the_port_is_accepted() {
    // given: a TCP port and a UDP device on the same number
    let dir = temp_dir();
    let mut state = new_state(&dir);
    let node = StubNode::new();
    let body = put_body(
        state.file_report.rev,
        serde_json::json!({"ports": {
            "published": [port(8080, "tcp")],
            "devices": [device(8080, "udp")],
        }}),
    );

    // then: accepted, both lists stored
    let (status, _) = body_json(state.put(&body, &node));
    assert_eq!(status, StatusCode::OK);
    assert_eq!(state.file_settings.net.ports_published.len(), 1);
    assert_eq!(state.file_settings.net.ports_devices.len(), 1);
    cleanup(&dir);
}

#[test]
fn device_with_a_public_address_is_422() {
    let dir = temp_dir();
    let mut state = new_state(&dir);
    let node = StubNode::new();
    let mut bad = device(8080, "tcp");
    bad["address"] = "8.8.8.8:53".into();
    let body = put_body(
        state.file_report.rev,
        serde_json::json!({"ports": {"devices": [bad]}}),
    );
    let (status, v) = body_json(state.put(&body, &node));
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(v["fields"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f["path"] == "ports.devices"));
    cleanup(&dir);
}

#[test]
fn old_device_overlap_does_not_block_other_fields() {
    // given: the settings already hold a device and a port on the same pair (a file edited by hand)
    let dir = temp_dir();
    let mut state = new_state(&dir);
    let node = StubNode::new();
    let body = put_body(
        state.file_report.rev,
        serde_json::json!({"ports": {"devices": [device(8080, "tcp")]}}),
    );
    assert_eq!(body_json(state.put(&body, &node)).0, StatusCode::OK);
    let old_port = crate::ports_sharing::Published {
        port: 8080,
        proto: crate::ports_sharing::Proto::Tcp,
        name: "web".into(),
        audience: crate::ports_sharing::Audience::All,
    };
    state.file_settings.net.ports_published = vec![old_port];

    // when: a PUT changes another field
    let body = put_body(
        state.file_report.rev,
        serde_json::json!({"checks": {"interval_sec": 600}}),
    );
    let (status, v) = body_json(state.put(&body, &node));

    // then: 200, the field is written, both lists stay
    assert_eq!(status, StatusCode::OK, "body: {v}");
    assert_eq!(state.file_settings.net.check_interval_sec, 600);
    assert_eq!(state.file_settings.net.ports_published.len(), 1);
    assert_eq!(state.file_settings.net.ports_devices.len(), 1);

    // when: a PUT adds a new overlapping pair
    let body = put_body(
        state.file_report.rev,
        serde_json::json!({"ports": {"devices": [device(8080, "tcp"), device(9090, "tcp")],
            "published": [port(8080, "tcp"), port(9090, "tcp")]}}),
    );
    let (status, v) = body_json(state.put(&body, &node));

    // then: 422 for the new pair
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "body: {v}");
    assert!(v["fields"][0]["message"].as_str().unwrap().contains("9090"));
    cleanup(&dir);
}
