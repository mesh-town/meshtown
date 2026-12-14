//! Tests of the `ports.used_sites` list: reading, writing back, and what it refuses.

use serde_json::{json, Value};

use crate::config::config_file::settings::Settings;
use crate::config::config_file::test_support::test_secret;
use crate::config::config_file::{parse_text, render_config_file, ParsedConfigFile};
use crate::ports_sharing::sites::UsedSite;
use crate::transport::net::NodeSecret;

fn host(seed: u8) -> String {
    NodeSecret::from_bytes(&[seed; 32]).peer_id().to_string()
}

fn parse_used(list: Value) -> ParsedConfigFile {
    let text = json!({ "config": { "version": 1, "ports": { "used_sites": list } } }).to_string();
    parse_text(&text).expect("the document parsed")
}

fn dropped(list: Value) -> bool {
    let p = parse_used(list);
    p.settings.net.ports_used_sites.is_empty()
        && p.field_errors.len() == 1
        && p.field_errors[0].field_path == "ports.used_sites"
}

#[test]
fn used_sites_round_trip() {
    let used = vec![
        UsedSite {
            name: "stand.corp.example".into(),
            node: NodeSecret::from_bytes(&[7; 32]).peer_id(),
        },
        UsedSite {
            name: "wiki".into(),
            node: NodeSecret::from_bytes(&[8; 32]).peer_id(),
        },
    ];
    let mut settings = Settings::default();
    settings.net.ports_used_sites = used.clone();
    let text = render_config_file(1, 1_800_000_000, &test_secret(), &settings);
    let back = parse_text(&text).expect("parsed");
    assert!(back.field_errors.is_empty(), "{:?}", back.field_errors);
    assert_eq!(back.settings.net.ports_used_sites, used);
    let at = |k: &str| text.find(k).unwrap_or(usize::MAX);
    assert!(
        at("\"node\"") < at("\"name\": \"stand"),
        "node comes before name"
    );
    assert!(back.settings.net.ports_sites.is_empty());
}

#[test]
fn used_name_is_stored_in_its_plain_form() {
    let p = parse_used(json!([{"name": "Stand.Corp.", "node": host(7)}]));
    assert!(p.field_errors.is_empty(), "{:?}", p.field_errors);
    assert_eq!(p.settings.net.ports_used_sites[0].name, "stand.corp");
}

#[test]
fn repeated_used_name_drops_the_list() {
    let first = json!({"name": "stand", "node": host(7)});
    let again = json!({"name": "Stand.", "node": host(8)});
    assert!(dropped(json!([first.clone(), again])));
    assert!(dropped(json!([first.clone(), first])));
}

#[test]
fn bad_used_site_drops_whole_list() {
    let good = json!({"name": "a", "node": host(7)});
    let bad = [
        json!({"name": "localhost", "node": host(8)}),
        json!({"name": "10.0.0.1", "node": host(8)}),
        json!({"name": "x.meshtown", "node": host(8)}),
        json!({"name": "*.corp", "node": host(8)}),
        json!({"node": host(8)}),
        json!({"name": "b"}),
        json!({"name": "b", "node": "not-a-node"}),
        json!({"name": "b", "node": 5}),
        json!({"name": 5, "node": host(8)}),
    ];
    for entry in bad {
        assert!(dropped(json!([good.clone(), entry.clone()])), "{entry}");
    }
    assert!(dropped(json!("stand")));
}

#[test]
fn used_sites_over_the_limit_drop_the_list() {
    let many = |n: usize| -> Value {
        (0..n)
            .map(|i| json!({"name": format!("host{i}"), "node": host(7)}))
            .collect()
    };
    let p = parse_used(many(64));
    assert!(p.field_errors.is_empty(), "{:?}", p.field_errors);
    assert_eq!(p.settings.net.ports_used_sites.len(), 64);
    assert!(dropped(many(65)));
}
