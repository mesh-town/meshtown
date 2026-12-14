//! `vpn status`, `vpn off` and `vpn on` of the real binary against a node on its own settings folder. The node
//! never switches the VPN on here: `vpn on` is run only without a node.

#[path = "common/cli_node.rs"]
mod cli_node;

use cli_node::{free_port, scratch_dir, stderr as err, stdout as out, CliNode};

#[test]
fn vpn_on_without_node_exits_3() {
    let dir = scratch_dir("vpn-on-off");
    let o = cli_node::cli_in(&["vpn", "on"], &dir, free_port());
    assert_eq!(o.status.code(), Some(3), "stdout: {}", out(&o));
    assert!(err(&o).contains("is not running"), "stderr: {}", err(&o));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn vpn_status_on_live_node() {
    let node = CliNode::start(&[]);
    let o = node.cli(&["vpn", "status"]);
    assert_eq!(o.status.code(), Some(0), "stderr: {}", err(&o));
    assert!(out(&o).starts_with("VPN: off"), "stdout: {}", out(&o));
    let json = node.cli(&["vpn", "status", "--json"]);
    let reply: serde_json::Value = serde_json::from_str(out(&json).trim()).expect("one JSON line");
    assert_eq!(reply["status"], "off", "{reply}");
    assert!(reply["available"].is_boolean(), "{reply}");
    assert!(reply["reason"].is_string(), "{reply}");
}

#[test]
fn vpn_off_on_live_node_ends_with_off() {
    let node = CliNode::start(&[]);
    let o = node.cli(&["vpn", "off"]);
    assert_eq!(o.status.code(), Some(0), "stderr: {}", err(&o));
    assert!(err(&o).contains("The VPN is off."), "stderr: {}", err(&o));
    let again = node.cli(&["vpn", "status"]);
    assert!(out(&again).starts_with("VPN: off"), "{}", out(&again));
}

/// The refusal comes from the real check of the session, before any node or service is asked. Linux only: the other
/// systems have no rule yet.
#[cfg(target_os = "linux")]
#[test]
fn config_set_tunnel_on_refused_in_tmux() {
    use std::time::Duration;

    let dir = scratch_dir("config-set-tmux");
    let file = dir.join("config.json");
    let args = [
        "config",
        "set",
        "tunnel.enabled",
        "true",
        "--config",
        file.to_str().unwrap(),
        "--web-port",
        &free_port().to_string(),
    ];
    let mut run = CliNode::spawn_with(dir, &args, |c| {
        c.env("TMUX", "x");
    });
    let status = run
        .wait_exit(Duration::from_secs(20))
        .expect("the command ends");
    run.drain();
    assert_eq!(status.code(), Some(1));
    assert!(run.has_line("cannot tell"));
    assert!(!file.exists());
}

/// `run --set` that switches the VPN on is refused by the real check of the session, before the node starts.
#[cfg(target_os = "linux")]
#[test]
fn run_set_tunnel_on_refused_in_tmux() {
    use std::time::Duration;

    let dir = scratch_dir("run-set-tmux");
    let file = dir.join("config.json");
    let args = [
        "run",
        "--set",
        "tunnel.enabled=true",
        "--config",
        file.to_str().unwrap(),
        "--web-port",
        &free_port().to_string(),
    ];
    let mut run = CliNode::spawn_with(dir, &args, |c| {
        c.env("TMUX", "x");
    });
    let status = run
        .wait_exit(Duration::from_secs(20))
        .expect("the command ends");
    run.drain();
    assert_eq!(status.code(), Some(1));
    assert!(run.has_line("cannot tell"));
    assert!(!run.has_line("?token="));
    assert!(!file.exists());
}

/// A list edit that would switch the VPN on is refused; the list of the node stays empty.
#[cfg(target_os = "linux")]
#[test]
fn apps_add_that_starts_vpn_refused_in_tmux() {
    let settings =
        r#"{"config":{"version":1,"tunnel":{"enabled":true,"apps_mode":"selected","apps":[]}}}"#;
    let node = CliNode::start_with_config(settings, &[]);
    let file = node.dir.join("config.json");
    let o = std::process::Command::new(env!("CARGO_BIN_EXE_meshtown"))
        .args(["vpn", "apps", "add", "x", "--config"])
        .arg(&file)
        .args(["--web-port", &node.port.to_string()])
        .env("TMUX", "x")
        .env("HOME", &node.dir)
        .env("XDG_CONFIG_HOME", &node.dir)
        .output()
        .expect("start meshtown");
    assert_eq!(o.status.code(), Some(1), "stderr: {}", err(&o));
    assert!(err(&o).contains("cannot tell"), "stderr: {}", err(&o));
    let list = node.cli(&["vpn", "apps", "list", "--json"]);
    let reply: serde_json::Value = serde_json::from_str(out(&list).trim()).expect("one JSON line");
    let unchanged = serde_json::json!({"mode": "selected", "apps": []});
    assert_eq!(reply, unchanged);
}
