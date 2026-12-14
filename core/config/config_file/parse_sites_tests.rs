//! Tests of the `ports.sites` list: reading, writing back, and what it refuses.

use serde_json::{json, Value};

use crate::config::config_file::settings::Settings;
use crate::config::config_file::test_support::test_secret;
use crate::config::config_file::{parse_text, render_config_file, ParsedConfigFile};
use crate::ports_sharing::sites::Site;
use crate::ports_sharing::types::Audience;
use crate::transport::net::NodeSecret;

fn parse_sites(list: Value) -> ParsedConfigFile {
    let text = json!({ "config": { "version": 1, "ports": { "sites": list } } }).to_string();
    parse_text(&text).expect("the document parsed")
}

fn dropped(list: Value) -> bool {
    let p = parse_sites(list);
    p.settings.net.ports_sites.is_empty()
        && p.field_errors.len() == 1
        && p.field_errors[0].field_path == "ports.sites"
}

#[test]
fn sites_list_round_trips() {
    let node = NodeSecret::from_bytes(&[7; 32]).peer_id();
    let sites = vec![
        Site {
            name: "stand.corp.example".into(),
            ports: vec![443, 80],
            audience: Audience::All,
        },
        Site {
            name: "wiki".into(),
            ports: vec![8080],
            audience: Audience::Nodes(vec![node]),
        },
    ];
    let mut settings = Settings::default();
    settings.net.ports_sites = sites.clone();
    let text = render_config_file(1, 1_800_000_000, &test_secret(), &settings);
    let back = parse_text(&text).expect("parsed");
    assert!(back.field_errors.is_empty(), "{:?}", back.field_errors);
    assert_eq!(back.settings.net.ports_sites, sites);
    let at = |k: &str| text.find(k).unwrap_or(usize::MAX);
    assert!(at("\"name\"") < at("\"ports\": [") && at("\"ports\": [") < at("\"for\""));
    assert!(back.settings.net.ports_published.is_empty());
    assert!(back.settings.net.ports_devices.is_empty());
}

#[test]
fn site_name_is_stored_in_its_plain_form() {
    let list = json!([{"name": "Stand.Corp.", "ports": [80], "for": "all"}]);
    let p = parse_sites(list);
    assert!(p.field_errors.is_empty(), "{:?}", p.field_errors);
    assert_eq!(p.settings.net.ports_sites[0].name, "stand.corp");
}

#[test]
fn bad_site_drops_whole_list() {
    let good = json!({"name": "a", "ports": [80], "for": "all"});
    let bad = [
        json!({"name": "localhost", "ports": [80], "for": "all"}),
        json!({"name": "10.0.0.1", "ports": [80], "for": "all"}),
        json!({"name": "x.meshtown", "ports": [80], "for": "all"}),
        json!({"name": "*.corp", "ports": [80], "for": "all"}),
        json!({"ports": [80], "for": "all"}),
        json!({"name": "b", "for": "all"}),
        json!({"name": "b", "ports": [], "for": "all"}),
        json!({"name": "b", "ports": [0], "for": "all"}),
        json!({"name": "b", "ports": [70000], "for": "all"}),
        json!({"name": "b", "ports": [80, 80], "for": "all"}),
        json!({"name": "b", "ports": ["80"], "for": "all"}),
        json!({"name": "b", "ports": (1..=17).collect::<Vec<u16>>(), "for": "all"}),
        json!({"name": "b", "ports": [80]}),
        json!({"name": "b", "ports": [80], "for": ["nope"]}),
        json!({"name": "a", "ports": [81], "for": "all"}),
    ];
    for entry in bad {
        assert!(dropped(json!([good.clone(), entry.clone()])), "{entry}");
    }
    assert!(dropped(json!({"name": "a"})));
}

#[test]
fn sixteen_ports_and_sixty_four_sites_are_allowed() {
    let ports: Vec<u16> = (1..=16).collect();
    let one = json!([{"name": "a", "ports": ports, "for": "all"}]);
    assert_eq!(parse_sites(one).settings.net.ports_sites[0].ports.len(), 16);
    let many = |n: u32| -> Value {
        (0..n)
            .map(|i| json!({"name": format!("s{i}"), "ports": [80], "for": "all"}))
            .collect()
    };
    assert_eq!(parse_sites(many(64)).settings.net.ports_sites.len(), 64);
    assert!(dropped(many(65)));
}

#[test]
fn old_file_without_sites_is_read() {
    let text = json!({ "config": { "version": 1, "ports": { "published": [] } } }).to_string();
    let p = parse_text(&text).expect("parsed");
    assert!(p.field_errors.is_empty(), "{:?}", p.field_errors);
    assert!(p.settings.net.ports_sites.is_empty());
}

#[test]
fn file_without_sites_is_written_with_an_empty_list_and_read_back() {
    let text = render_config_file(1, 1_800_000_000, &test_secret(), &Settings::default());
    assert!(text.contains("\"sites\": []"), "{text}");
    let back = parse_text(&text).expect("parsed");
    assert!(back.field_errors.is_empty(), "{:?}", back.field_errors);
    assert!(back.settings.net.ports_sites.is_empty());
}
