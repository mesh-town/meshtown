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
