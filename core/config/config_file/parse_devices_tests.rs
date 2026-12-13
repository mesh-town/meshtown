//! Tests of the `ports.devices` list: reading, writing back, and the addresses it refuses.

use std::net::SocketAddrV4;

use serde_json::{json, Value};

use crate::config::config_file::settings::Settings;
use crate::config::config_file::test_support::test_secret;
use crate::config::config_file::{parse_text, render_config_file, ParsedConfigFile};
use crate::ports_sharing::types::{Audience, Proto, SharedDevice};
use crate::transport::net::NodeSecret;

fn parse_devices(list: Value) -> ParsedConfigFile {
    let text = json!({ "config": { "version": 1, "ports": { "devices": list } } }).to_string();
    parse_text(&text).expect("the document parsed")
}

fn device(port: u16, proto: Proto, address: &str, audience: Audience) -> SharedDevice {
    SharedDevice {
        port,
        proto,
        name: format!("dev{port}"),
        audience,
        address: address.parse::<SocketAddrV4>().unwrap(),
    }
}

#[test]
fn device_entry_round_trips() {
    // given: a TCP device for everyone and a UDP device for one node
    let node = NodeSecret::from_bytes(&[7; 32]).peer_id();
    let devices = vec![
        device(8080, Proto::Tcp, "192.168.1.50:80", Audience::All),
        device(
            5000,
            Proto::Udp,
            "10.1.2.3:5001",
            Audience::Nodes(vec![node]),
        ),
    ];
    let mut settings = Settings::default();
    settings.net.ports_devices = devices.clone();
    // when: the file is written and read again
    let text = render_config_file(1, 1_800_000_000, &test_secret(), &settings);
    let back = parse_text(&text).expect("parsed");
    // then: nothing is lost, and the address sits between the name and the audience
    assert!(back.field_errors.is_empty(), "{:?}", back.field_errors);
    assert_eq!(back.settings.net.ports_devices, devices);
    let at = |k: &str| text.find(k).unwrap_or(usize::MAX);
    assert!(at("\"name\"") < at("\"address\"") && at("\"address\"") < at("\"for\""));
    // and: a device does not leak into the list of ports
    assert!(back.settings.net.ports_published.is_empty());
}

#[test]
fn device_address_outside_private_ranges_is_rejected() {
    let bad = [
        "127.0.0.1:80",
        "169.254.1.1:80",
        "198.18.0.1:80",
        "8.8.8.8:53",
        "100.100.100.100:80",
        "[fd00::1]:80",
        "stand.corp:80",
        "192.168.1.50:0",
        "192.168.1.50",
    ];
    for address in bad {
        // when: one entry has the address
        let list = json!([{"port": 80, "name": "x", "address": address, "for": "all"}]);
        let p = parse_devices(list);
        // then: the whole list is dropped with one error
        assert!(p.settings.net.ports_devices.is_empty(), "{address}");
        assert_eq!(p.field_errors.len(), 1, "{address}: {:?}", p.field_errors);
        assert_eq!(p.field_errors[0].field_path, "ports.devices", "{address}");
    }
    // and: one bad entry drops the good one beside it
    let mixed = json!([
        {"port": 80, "address": "192.168.1.50:80", "for": "all"},
        {"port": 81, "address": "127.0.0.1:80", "for": "all"},
    ]);
    assert!(parse_devices(mixed).settings.net.ports_devices.is_empty());
    // and: no address at all is refused
    let none = json!([{"port": 80, "for": "all"}]);
    assert_eq!(parse_devices(none).field_errors.len(), 1);
}

#[test]
fn repeated_pair_in_the_device_list_is_rejected() {
    let list = json!([
        {"port": 80, "address": "10.0.0.1:80", "for": "all"},
        {"port": 80, "address": "10.0.0.2:80", "for": "all"},
    ]);
    assert_eq!(parse_devices(list).field_errors.len(), 1);
    let other_proto = json!([
        {"port": 80, "address": "10.0.0.1:80", "for": "all"},
        {"port": 80, "proto": "udp", "address": "10.0.0.2:80", "for": "all"},
    ]);
    assert_eq!(
        parse_devices(other_proto).settings.net.ports_devices.len(),
        2
    );
}

#[test]
fn the_device_list_holds_up_to_64_entries() {
    let entries = |n: u16| -> Value {
        (1..=n)
            .map(|i| json!({"port": i, "address": "10.0.0.1:80", "for": "all"}))
            .collect()
    };
    assert_eq!(
        parse_devices(entries(64)).settings.net.ports_devices.len(),
        64
    );
    assert!(parse_devices(entries(65))
        .settings
        .net
        .ports_devices
        .is_empty());
}
