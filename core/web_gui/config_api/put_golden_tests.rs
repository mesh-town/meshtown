//! Golden tests of `PUT`/`GET /api/config` on the original code: the 422 texts for all
//! editable paths, the lists the API returns, and the internal path lists. The harness
//! (`temp_dir`, `new_state`, `put_body`, `body_json`, `StubNode`) comes from the parent `mod_tests.rs`.

use std::collections::BTreeSet;

use super::*;
use crate::config::config_file::fields;
use crate::transport::net::NodeSecret;

const PUBLISHED: &str = "a list of publications {port, proto, name, for} without repeated (proto, port), up to 64, proto is \"tcp\" (default) or \"udp\", for is \"all\" or a list of ids";
const OPENED: &str =
    "a list of {node, port, proto, local} without repeats of (node, proto, port) and (proto, local), up to 64, proto is \"tcp\" (default) or \"udp\"";
const DEVICES: &str =
    "a list of devices {port, proto, name, address, for} without repeated (proto, port), up to 64, address is a private IPv4 with a port, for is \"all\" or a list of ids";
const USED_SITES: &str =
    "a list of {name, node} without repeated names, up to 64, name is a host name in lower case ASCII, node is the id of the host";
const SITES: &str =
    "a list of sites {name, ports, for} without repeated names, up to 64, name is a host name in lower case ASCII, ports are 1 to 16 numbers without repeats, for is \"all\" or a list of ids";
const IFACES: &str =
    "a list of interface names without repeats ([] — automatic, [\"*\"] — no limits)";
const FLAG: &str = "true or false";
const OFF: &str = "false (enabling is unavailable in this build)";
const TUNNEL_BAD: &str = if fields::TUNNEL_SUPPORTED { FLAG } else { OFF };

type InvalidCase = (&'static str, Value, String);

fn case(path: &'static str, bad: Value, text: &str) -> InvalidCase {
    (path, bad, text.to_string())
}

/// 16 editable paths: a bad value and the 422 text in `fields[0].message`.
fn invalid_cases() -> Vec<InvalidCase> {
    let mut cases = invalid_front_cases();
    cases.extend(invalid_rest_cases());
    cases.extend(invalid_recv_cases());
    cases.extend(invalid_exit_cases());
    cases
}

fn invalid_front_cases() -> Vec<InvalidCase> {
    vec![
        case(
            "node.name",
            json!("x".repeat(65)),
            "a string up to 64 characters, not empty after trimming whitespace",
        ),
        case("web.access", json!("public"), "localhost or localnet"),
        case("web.ifaces", json!("br-lan"), IFACES),
        case("exit.enabled", json!("x"), FLAG),
        case("socks.enabled", json!("x"), FLAG),
        case("socks.port", json!(80), "a port 1024…65535"),
        case("socks.access", json!("public"), "localhost or localnet"),
        case("socks.ifaces", json!("br-lan"), IFACES),
        case("socks.strict", json!("yes"), FLAG),
        case("shadowsocks.enabled", json!("x"), FLAG),
        case("shadowsocks.port", json!(80), "a port 1024…65535"),
        case(
            "shadowsocks.endpoint",
            json!("host"),
            "an empty string or a string like host:port",
        ),
    ]
}

fn invalid_recv_cases() -> Vec<InvalidCase> {
    vec![
        case(
            "node.recv_window_fixed_kib",
            json!(65_537),
            "an integer 0…65536",
        ),
        case("node.recv_budget_mib", json!(65_537), "an integer 0…65536"),
    ]
}

fn invalid_rest_cases() -> Vec<InvalidCase> {
    vec![
        case("checks.enabled", json!("x"), FLAG),
        case("checks.interval_sec", json!(1), "an integer 30…86400"),
        case(
            "checks.doh_server",
            json!("nope"),
            "a string like address:port",
        ),
        case(
            "checks.provider_dns",
            json!(5),
            "a string like address:port or null",
        ),
        case("probe.interval_sec", json!(1), "an integer 5…86400"),
        case(
            "proxy.net",
            json!("AB"),
            "main or a network id: 6 characters a-z, 2-7",
        ),
        case(
            "route.exits",
            json!(["bad"]),
            "a list of node ids without repeats, up to 64",
        ),
        case(
            "route.country",
            json!("RUS"),
            "a country code of two letters or null",
        ),
        case("ports.published", json!(5), PUBLISHED),
        case("ports.devices", json!(5), DEVICES),
        case("ports.sites", json!(5), SITES),
        case("ports.used_sites", json!(5), USED_SITES),
        case("ports.opened", json!(5), OPENED),
        case("log.ring_lines", json!(1), "an integer 200…20000"),
        case(
            "log.readers",
            json!(5),
            "null (nobody), \"all\" or a list of up to 64 node ids",
        ),
        case("net.relay", json!("x"), "off or network"),
        case("autostart.enabled", json!("x"), FLAG),
        case("tunnel.enabled", json!("x"), TUNNEL_BAD),
        case(
            "tunnel.apps",
            json!("x"),
            "a list of up to 64 phrases, up to 260 characters each",
        ),
        case("tunnel.apps_mode", json!("some"), "all or selected"),
    ]
}

fn invalid_exit_cases() -> Vec<InvalidCase> {
    vec![
        case("exit.max_streams", json!(100_001), "an integer 0…100000"),
        case(
            "exit.stream_window_kib",
            json!(65_537),
            "an integer 0…65536",
        ),
        case(
            "exit.interface",
            json!(""),
            "an interface name (1–64 bytes, no control characters) or null — any network",
        ),
        case(
            "exit.internal_net",
            json!(["*.com"]),
            "a list of up to 64 entries: a site such as wiki.corp.example or *.corp.example, or a private address range such as 10.20.0.0/16",
        ),
    ]
}

mod put_with_invalid_value {
    use super::*;

    #[test]
    fn put_invalid_text_each_editable() {
        // given: a literal of one triple per path covers the whole list of editable paths
        let cases = invalid_cases();
        let covered: BTreeSet<String> = cases.iter().map(|c| c.0.to_string()).collect();
        assert_eq!(
            covered,
            set_of(&fields::editable_paths()),
            "the literal does not cover EDITABLE"
        );
        for (path, bad, text) in cases {
            // when: a PUT with an invalid value of one path
            let (status, v) = put_one(config_with(path, bad));
            // then: 422 invalid, one error on this path with the exact text
            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{path}: {v}");
            assert_eq!(v["error"], "invalid", "{path}: {v}");
            assert_eq!(v["fields"][0]["path"], path, "{path}: {v}");
            assert_eq!(v["fields"][0]["message"], text, "{path}: {v}");
            assert_eq!(v["fields"].as_array().unwrap().len(), 1, "{path}: {v}");
        }
    }
}

mod get_body_lists {
    use super::*;

    #[test]
    fn get_lists_golden() {
        // given: a fresh state; when: GET (`config_get_body`)
        let dir = temp_dir();
        let body = new_state(&dir).config_get_body();
        cleanup(&dir);
        // then: read_only (6) and restart_fields (7) as sets equal the literals
        let read_only = [
            "network.label",
            "network.masked",
            "web.port",
            "web.enabled",
            "autostart.available",
            "autostart.reason",
            "tunnel.available",
            "tunnel.reason",
        ];
        let restart_fields = [
            "net.relay",
            "node.recv_window_fixed_kib",
            "node.recv_budget_mib",
            "socks.enabled",
            "socks.port",
            "socks.access",
            "socks.ifaces",
            "checks.doh_server",
            "checks.provider_dns",
            "shadowsocks.enabled",
            "shadowsocks.port",
            "shadowsocks.endpoint",
        ];
        assert_eq!(strings_at(&body, "read_only"), set_of(&read_only));
        assert_eq!(strings_at(&body, "restart_fields"), set_of(&restart_fields));
    }
}

mod put_all_editable_at_once {
    use super::*;

    #[test]
    fn put_changed_and_pending_golden() {
        // given: valid non-default values for 16 paths (without autostart and tunnel)
        let id = NodeSecret::from_bytes(&[1u8; 32]).peer_id().to_string();
        let patch = json!({
            "node": { "name": "Kitchen" },
            "web": { "access": "localhost" },
            "exit": { "enabled": false, "max_streams": 7, "stream_window_kib": 256 },
            "socks": { "enabled": false, "port": 1090 },
            "checks": {
                "enabled": false, "interval_sec": 600,
                "doh_server": "9.9.9.9:443", "provider_dns": "8.8.8.8:53"
            },
            "probe": { "interval_sec": 120 },
            "route": { "exits": [id], "country": "RU" },
            "ports": {
                "published": [{ "port": 8080, "name": "web", "for": "all" }],
                "opened": [{ "node": id, "port": 80, "local": 8081 }]
            },
            "log": { "ring_lines": 500 }
        });
        // when: one PUT
        let (status, v) = put_one(patch);
        // then: `changed` — all 16, `restart_pending` — exactly the 5 paths that need a restart
        assert_eq!(status, StatusCode::OK, "{v}");
        let changed = [
            "node.name",
            "web.access",
            "exit.enabled",
            "exit.max_streams",
            "exit.stream_window_kib",
            "socks.enabled",
            "socks.port",
            "checks.enabled",
            "checks.interval_sec",
            "checks.doh_server",
            "checks.provider_dns",
            "probe.interval_sec",
            "route.exits",
            "route.country",
            "ports.published",
            "ports.opened",
            "log.ring_lines",
        ];
        let pending = [
            "socks.enabled",
            "socks.port",
            "checks.doh_server",
            "checks.provider_dns",
        ];
        assert_eq!(strings_at(&v, "changed"), set_of(&changed));
        assert_eq!(strings_at(&v, "restart_pending"), set_of(&pending));
    }
}

mod internal_lists {
    use super::*;

    const SHADOWSOCKS: [&str; 3] = [
        "shadowsocks.enabled",
        "shadowsocks.port",
        "shadowsocks.endpoint",
    ];

    fn former_restart_paths() -> Vec<&'static str> {
        let mut paths = vec![
            "net.relay",
            "node.recv_window_fixed_kib",
            "node.recv_budget_mib",
            "socks.enabled",
            "socks.port",
            "socks.access",
            "socks.ifaces",
            "checks.doh_server",
            "checks.provider_dns",
        ];
        paths.extend(SHADOWSOCKS);
        paths
    }

    #[test]
    fn internal_lists_golden() {
        // given: the former constants `EDITABLE` (17) and `NEEDS_RESTART` (5)
        let mut editable = vec![
            "node.name",
            "web.access",
            "web.ifaces",
            "exit.enabled",
            "socks.enabled",
            "socks.port",
            "socks.access",
            "socks.ifaces",
            "socks.strict",
            "checks.enabled",
            "checks.interval_sec",
            "checks.doh_server",
            "checks.provider_dns",
            "probe.interval_sec",
            "proxy.net",
            "route.exits",
            "route.country",
            "ports.published",
            "ports.devices",
            "ports.sites",
            "ports.used_sites",
            "ports.opened",
            "log.ring_lines",
            "log.readers",
            "net.relay",
            "exit.max_streams",
            "exit.stream_window_kib",
            "node.recv_window_fixed_kib",
            "node.recv_budget_mib",
            "exit.interface",
            "exit.internal_net",
            "autostart.enabled",
            "tunnel.enabled",
            "tunnel.apps",
            "tunnel.apps_mode",
        ];
        editable.extend(SHADOWSOCKS);
        let restart_paths = former_restart_paths();
        // then: the sets equal the literals
        assert_eq!(set_of(&fields::editable_paths()), set_of(&editable));
        assert_eq!(set_of(&fields::restart_paths()), set_of(&restart_paths));
    }
}

// ---- setup and helpers ----

use serde_json::json;

/// `{"a": {"b": value}}` at the path `a.b`.
fn config_with(path: &str, value: Value) -> Value {
    let (section, key) = path.split_once('.').expect("a path like section.key");
    json!({ section: { key: value } })
}

/// A fresh page state, one `PUT` with a patch, the response.
fn put_one(patch: Value) -> (StatusCode, Value) {
    let dir = temp_dir();
    let mut state = new_state(&dir);
    let rev = state.file_report.rev;
    let resp = state.put(&put_body(rev, patch), &StubNode::new());
    let answer = body_json(resp);
    cleanup(&dir);
    answer
}

fn set_of(paths: &[&str]) -> BTreeSet<String> {
    paths.iter().map(|p| p.to_string()).collect()
}

/// The array of strings under the key `key` of the response, as a set.
fn strings_at(body: &Value, key: &str) -> BTreeSet<String> {
    body[key]
        .as_array()
        .unwrap_or_else(|| panic!("{key} is not an array: {body}"))
        .iter()
        .map(|s| s.as_str().expect("string").to_string())
        .collect()
}

mod put_text_rows {
    use super::*;

    #[test]
    fn put_file_only_path_keeps_raw_text() {
        // given: an invalid path that the page does not edit; then: the raw parse message
        let (status, v) = put_one(config_with("probe.full_cycle", json!(5)));
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{v}");
        let msg = v["fields"][0]["message"].as_str().unwrap_or_default();
        assert!(msg.starts_with("file has 5, expected"), "{msg}");
    }
}

mod put_apps_mode {
    use super::*;

    #[test]
    fn put_all_mode_keeps_the_stored_list() {
        // given: a saved list in mode selected
        let dir = temp_dir();
        let mut state = new_state(&dir);
        let node = StubNode::new();
        let rev = state.file_report.rev;
        let patch = json!({"tunnel": {"apps": ["chrome.exe"], "apps_mode": "selected"}});
        let (status, v) = body_json(state.put(&put_body(rev, patch), &node));
        assert_eq!(status, StatusCode::OK, "{v}");
        // when: only the mode goes back to all
        let rev = state.file_report.rev;
        let patch = json!({"tunnel": {"apps_mode": "all"}});
        let (status, v) = body_json(state.put(&put_body(rev, patch), &node));
        // then: the list is as it was
        assert_eq!(status, StatusCode::OK, "{v}");
        let process = &state.file_settings.process;
        assert_eq!(process.tunnel_apps, vec!["chrome.exe"]);
        assert_eq!(process.tunnel_apps_mode.as_str(), "all");
        cleanup(&dir);
    }

    #[test]
    fn put_apps_alone_keeps_mode_all() {
        // given: the default state, mode all
        let dir = temp_dir();
        let mut state = new_state(&dir);
        let rev = state.file_report.rev;
        // when: only the list is written
        let patch = json!({"tunnel": {"apps": ["chrome.exe"]}});
        let (status, v) = body_json(state.put(&put_body(rev, patch), &StubNode::new()));
        // then: the list is stored, the mode stays all
        assert_eq!(status, StatusCode::OK, "{v}");
        let process = &state.file_settings.process;
        assert_eq!(process.tunnel_apps, vec!["chrome.exe"]);
        assert_eq!(process.tunnel_apps_mode.as_str(), "all");
        cleanup(&dir);
    }
}
