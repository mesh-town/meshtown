//! The `access` group of the real binary: `access`, `access page`, `access proxy` and `access ifaces`, against a
//! running node (a real `run` process) and against a bare settings file.

#[path = "common/cli_node.rs"]
mod cli_node;

use std::path::{Path, PathBuf};

use meshtown_core::config::config_file::{new_secret, save_config_file, Settings};
use meshtown_core::members::network_key::{managed_key_with_label, NetworkKey};
use meshtown_core::transport::net::NodeSecret;
use serde_json::Value;

use cli_node::{
    cli_in as mesh, free_port, private_dir, scratch_dir, stderr as err, stdout as out, CliNode,
};

/// A fresh directory only its owner can enter, so the commands have nothing to warn about.
/// A valid managed network key of a fresh base.
fn good_key() -> String {
    let root = NodeSecret::from_bytes(&[31; 32]).peer_id();
    let base = NetworkKey::generate().unwrap().to_bytes();
    managed_key_with_label(None, &base, &root)
}

/// A directory with a settings file at revision 1 and no node behind it.
fn seeded(tag: &str) -> PathBuf {
    let dir = private_dir(tag);
    let secret = new_secret().expect("secret");
    save_config_file(
        &dir.join("config.json"),
        None,
        1,
        &secret,
        &Settings::default(),
    )
    .expect("settings file");
    dir
}

fn config_json(dir: &Path) -> Value {
    let text = std::fs::read_to_string(dir.join("config.json")).expect("config.json");
    serde_json::from_str(&text).expect("JSON")
}

const PAGE_WARNING: &str = "The page does not encrypt the connection. On a network that you do not trust, other people can read your password. To allow only this computer, run: meshtown access page localhost.";
const PROXY_WARNING: &str = "The proxy has no password. Any device in the local network can use it. To allow only this computer, run: meshtown access proxy localhost.";

fn assert_warns(o: &std::process::Output, warning: &str) {
    assert!(err(o).contains(warning), "stderr: {}", err(o));
}

const PAGE_LOCALHOST: &str = r#"{"config":{"version":1,"web":{"access":"localhost"}}}"#;

fn lines(o: &std::process::Output) -> Vec<String> {
    out(o).lines().map(str::to_string).collect()
}

#[test]
fn page_live_localhost_is_immediate() {
    let node = CliNode::start_with_config(PAGE_LOCALHOST, &[]);
    let o = node.cli(&["access", "page", "localhost"]);
    assert_eq!(o.status.code(), Some(0), "stderr: {}", err(&o));
    assert!(
        err(&o).contains("takes effect immediately"),
        "stderr: {}",
        err(&o)
    );
    assert_eq!(out(&o), "", "a write prints nothing on stdout");
}

#[test]
fn page_live_localnet_needs_restart() {
    let node = CliNode::start_with_config(PAGE_LOCALHOST, &[]);
    let o = node.cli(&["access", "page", "localnet"]);
    assert_eq!(o.status.code(), Some(0), "stderr: {}", err(&o));
    assert!(
        err(&o).contains("after Mesh Town restarts"),
        "stderr: {}",
        err(&o)
    );
    assert_eq!(out(&o), "");
    assert_warns(&o, PAGE_WARNING);
    let shown = node.cli(&["access"]);
    assert_eq!(lines(&shown)[0], "page localnet", "stdout: {}", out(&shown));
}

#[test]
fn page_offline_writes_field_and_bumps_rev() {
    let dir = seeded("access-off");
    let before = config_json(&dir);
    let o = mesh(&["access", "page", "localhost"], &dir, free_port());
    assert_eq!(o.status.code(), Some(0), "stderr: {}", err(&o));
    assert!(
        err(&o).contains("applies when it starts"),
        "stderr: {}",
        err(&o)
    );
    assert_eq!(out(&o), "");
    let after = config_json(&dir);
    assert_eq!(after["config"]["web"]["access"], "localhost", "{after}");
    assert!(
        after["rev"].as_u64() > before["rev"].as_u64(),
        "{before} -> {after}"
    );
    assert!(dir.join("web-access-chosen").exists(), "no mark file");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn offline_without_file_is_error_code_1() {
    let dir = scratch_dir("access-nofile");
    let o = mesh(&["access", "page", "localhost"], &dir, free_port());
    assert_eq!(o.status.code(), Some(1), "stdout: {}", out(&o));
    assert!(err(&o).contains("no settings file"), "stderr: {}", err(&o));
    assert!(!dir.join("config.json").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn bogus_mode_is_code_2() {
    let dir = scratch_dir("access-bogus");
    let o = mesh(&["access", "page", "everyone"], &dir, free_port());
    assert_eq!(o.status.code(), Some(2), "stdout: {}", out(&o));
    let text = err(&o);
    assert!(
        text.contains("localhost") && text.contains("localnet"),
        "stderr: {text}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// The page answers before the network is up; the restart is refused with "is starting" until then.
fn restart_when_ready(node: &CliNode) -> std::process::Output {
    access_proxy_when_ready(node, "localnet")
}

/// `access proxy <value>`, repeated while the node asks to run the command again.
/// Joining the DHT takes seconds, longer when the bootstrap node does not answer.
fn access_proxy_when_ready(node: &CliNode, value: &str) -> std::process::Output {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    loop {
        let o = node.cli(&["access", "proxy", value]);
        let busy = err(&o).contains("Run the command again");
        if !busy || std::time::Instant::now() > deadline {
            return o;
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
}

#[test]
fn proxy_restart_refused_is_code_1_and_keeps_value() {
    let port = free_port().to_string();
    let node = CliNode::start(&["--socks", "--socks-port", &port]);
    let o = node.cli(&["access", "proxy", "localnet"]);
    assert_eq!(o.status.code(), Some(1), "stderr: {}", err(&o));
    let text = err(&o);
    assert!(
        text.contains("saved the setting but could not restart the proxy"),
        "stderr: {text}"
    );
    assert!(!text.contains("refused (code"), "stderr: {text}");
    assert_eq!(out(&o), "");
    let shown = node.cli(&["access"]);
    assert_eq!(shown.status.code(), Some(0), "stderr: {}", err(&shown));
    assert!(
        lines(&shown).contains(&"proxy localnet".to_string()),
        "{}",
        out(&shown)
    );
}

#[test]
fn proxy_live_restarts_real_node() {
    let port = free_port().to_string();
    let config = format!(
        r#"{{"config":{{"version":1,"web":{{"access":"localhost"}},"network":{{"key":"{}"}}}}}}"#,
        good_key()
    );
    let node = CliNode::start_with_config(&config, &["--socks", "--socks-port", &port]);
    let same = access_proxy_when_ready(&node, "localhost");
    assert_eq!(same.status.code(), Some(0), "stderr: {}", err(&same));
    assert!(err(&same).contains("unchanged"), "stderr: {}", err(&same));
    let o = restart_when_ready(&node);
    assert_eq!(o.status.code(), Some(0), "stderr: {}", err(&o));
    assert!(err(&o).contains("proxy restarting"), "stderr: {}", err(&o));
    assert_warns(&o, PROXY_WARNING);
    let shown = node.cli(&["access"]);
    assert_eq!(shown.status.code(), Some(0), "stderr: {}", err(&shown));
    assert!(
        lines(&shown).contains(&"proxy localnet".to_string()),
        "{}",
        out(&shown)
    );
}

/// An address of this machine other than loopback, if it has one.
fn lan_address() -> Option<std::net::IpAddr> {
    let probe = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    probe.connect("192.0.2.1:9").ok()?;
    let ip = probe.local_addr().ok()?.ip();
    (!ip.is_loopback() && !ip.is_unspecified()).then_some(ip)
}

/// Waits until the proxy answers on the address of this machine other than loopback (up to 30 s).
fn wait_until_widened(port: u16) {
    let Some(ip) = lan_address() else {
        return std::thread::sleep(std::time::Duration::from_secs(8));
    };
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    let addr = std::net::SocketAddr::new(ip, port);
    while std::time::Instant::now() < deadline {
        let open = std::net::TcpStream::connect_timeout(&addr, std::time::Duration::from_secs(1));
        if open.is_ok() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
}

#[test]
fn proxy_narrowed_again_without_reading_the_page() {
    // given: a proxy on localhost, widened to localnet by one command
    let port = free_port();
    let config = format!(
        r#"{{"config":{{"version":1,"web":{{"access":"localhost"}},"network":{{"key":"{}"}}}}}}"#,
        good_key()
    );
    let node = CliNode::start_with_config(&config, &["--socks", "--socks-port", &port.to_string()]);
    let widened = restart_when_ready(&node);
    assert_eq!(widened.status.code(), Some(0), "stderr: {}", err(&widened));
    wait_until_widened(port);
    // when: it is narrowed again, nothing has read the state of the node in between
    let narrowed = access_proxy_when_ready(&node, "localhost");
    // then: the proxy is restarted, not left as "unchanged", and the wide address is closed
    assert_eq!(
        narrowed.status.code(),
        Some(0),
        "stderr: {}",
        err(&narrowed)
    );
    assert!(
        err(&narrowed).contains("proxy restarting"),
        "stderr: {}",
        err(&narrowed)
    );
    std::thread::sleep(std::time::Duration::from_secs(2));
    if let Some(ip) = lan_address() {
        let reach = std::net::TcpStream::connect_timeout(
            &std::net::SocketAddr::new(ip, port),
            std::time::Duration::from_secs(2),
        );
        assert!(reach.is_err(), "the proxy still listens on {ip}");
    }
}

#[test]
fn proxy_offline_writes_socks_access() {
    let dir = seeded("access-proxy-off");
    let before = config_json(&dir);
    let o = mesh(&["access", "proxy", "localnet"], &dir, free_port());
    assert_eq!(o.status.code(), Some(0), "stderr: {}", err(&o));
    assert!(
        err(&o).contains("proxy access: localnet"),
        "stderr: {}",
        err(&o)
    );
    assert_warns(&o, PROXY_WARNING);
    let after = config_json(&dir);
    assert_eq!(after["config"]["socks"]["access"], "localnet", "{after}");
    assert_eq!(after["config"]["web"], before["config"]["web"], "{after}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn ifaces_live_writes_both_fields() {
    let node = CliNode::start(&[]);
    let o = node.cli(&["access", "ifaces", "br-lan", "lo"]);
    assert_eq!(o.status.code(), Some(0), "stderr: {}", err(&o));
    assert!(
        err(&o).contains("Interface list saved"),
        "stderr: {}",
        err(&o)
    );
    let doc = config_json(&node.dir);
    for section in ["socks", "web"] {
        assert_eq!(
            doc["config"][section]["ifaces"],
            serde_json::json!(["br-lan", "lo"]),
            "{doc}"
        );
    }
}

#[test]
fn ifaces_if_unset_creates_file_when_absent() {
    let dir = private_dir("access-seed");
    let o = mesh(
        &["access", "ifaces", "br0", "--if-unset"],
        &dir,
        free_port(),
    );
    assert_eq!(o.status.code(), Some(0), "stderr: {}", err(&o));
    assert_eq!(out(&o), "");
    let doc = config_json(&dir);
    assert_eq!(
        doc["config"]["web"]["ifaces"],
        serde_json::json!(["br0"]),
        "{doc}"
    );
    assert_eq!(
        doc["config"]["socks"]["ifaces"],
        serde_json::json!(["br0"]),
        "{doc}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn ifaces_if_unset_skips_when_key_present() {
    let dir = seeded("access-skip");
    let before = std::fs::read(dir.join("config.json")).unwrap();
    let o = mesh(
        &["access", "ifaces", "br0", "--if-unset"],
        &dir,
        free_port(),
    );
    assert_eq!(o.status.code(), Some(0), "stderr: {}", err(&o));
    assert!(
        err(&o).contains("Interface list unchanged"),
        "stderr: {}",
        err(&o)
    );
    assert_eq!(out(&o), "");
    assert_eq!(std::fs::read(dir.join("config.json")).unwrap(), before);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn ifaces_if_unset_runs_without_node_on_busy_port() {
    let busy = std::net::TcpListener::bind("127.0.0.1:0").expect("port");
    let port = busy.local_addr().unwrap().port();
    let dir = private_dir("access-busy");
    let started = std::time::Instant::now();
    let o = mesh(&["access", "ifaces", "br0", "--if-unset"], &dir, port);
    assert_eq!(o.status.code(), Some(0), "stderr: {}", err(&o));
    assert!(
        started.elapsed() < std::time::Duration::from_secs(4),
        "waited on the port"
    );
    assert!(dir.join("config.json").exists());
    drop(busy);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn wrong_token_never_falls_back_to_file() {
    let node = CliNode::start(&[]);
    let other = scratch_dir("access-token");
    std::fs::copy(node.dir.join("config.json"), other.join("config.json")).expect("copy");
    let before = std::fs::read(other.join("config.json")).unwrap();
    let o = mesh(&["access", "page", "localhost"], &other, node.port);
    assert_eq!(
        o.status.code(),
        Some(1),
        "stdout: {} stderr: {}",
        out(&o),
        err(&o)
    );
    assert_eq!(std::fs::read(other.join("config.json")).unwrap(), before);
    let _ = std::fs::remove_dir_all(&other);
}

#[test]
fn show_offline_three_lines() {
    let dir = seeded("access-show");
    let o = mesh(&["access"], &dir, free_port());
    assert_eq!(o.status.code(), Some(0), "stderr: {}", err(&o));
    assert_eq!(
        lines(&o),
        ["page localnet", "proxy localhost", "ifaces auto"]
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn show_live_json_shape() {
    let node = CliNode::start(&[]);
    let o = node.cli(&["access", "--json"]);
    assert_eq!(o.status.code(), Some(0), "stderr: {}", err(&o));
    assert_eq!(lines(&o).len(), 1, "stdout: {}", out(&o));
    let doc: Value = serde_json::from_str(&out(&o)).expect("one JSON line");
    for section in ["web", "socks"] {
        assert!(doc[section]["access"].is_string(), "{doc}");
        assert!(doc[section]["ifaces"].is_array(), "{doc}");
    }
    assert_eq!(doc.as_object().unwrap().len(), 2, "{doc}");
}

#[test]
fn write_commands_refuse_yes_json_net() {
    let dir = seeded("access-refuse");
    for flags in [&["--yes"][..], &["--json"], &["--town", "x"]] {
        let mut args = vec!["access", "page", "localhost"];
        args.extend_from_slice(flags);
        let o = mesh(&args, &dir, free_port());
        assert_eq!(o.status.code(), Some(2), "{flags:?}: {}", err(&o));
        assert!(
            err(&o).contains("does not accept"),
            "{flags:?}: {}",
            err(&o)
        );
    }
    assert_eq!(config_json(&dir)["rev"], 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn old_names_answer_code_2_with_replacement() {
    let dir = seeded("access-old");
    let cases = [
        (&["ifaces", "auto"][..], "access ifaces"),
        (&["access", "localhost"], "access page localhost"),
    ];
    for (args, replacement) in cases {
        let o = mesh(args, &dir, free_port());
        assert_eq!(o.status.code(), Some(2), "{args:?}: {}", err(&o));
        assert!(err(&o).contains(replacement), "{args:?}: {}", err(&o));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn page_offline_localnet_warns() {
    let dir = seeded("access-warn");
    let o = mesh(&["access", "page", "localnet"], &dir, free_port());
    assert_eq!(o.status.code(), Some(0), "stderr: {}", err(&o));
    assert_warns(&o, PAGE_WARNING);
    let _ = std::fs::remove_dir_all(&dir);
}
