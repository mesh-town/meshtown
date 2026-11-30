//! A settings file written by an older version still holds `transport.mode` (and `meshtown run` once took
//! `--relay-only` / `--no-relay`). The real binary must start with such a file, say that the field is
//! deprecated, and ignore it.

use std::time::Duration;

#[path = "common/cli_node.rs"]
mod cli_node;
use cli_node::{managed_key_text, scratch_dir, CliNode};

/// The time from launch to the end of the start phase.
const START_LIMIT: Duration = Duration::from_secs(30);
/// The line the node prints at the end of its start phase.
const READY_LINE: &str = "serving as exit for members";
/// The warning about the retired field.
const RETIRED_LINE: &str =
    "deprecated fields ignored and dropped on the next write: transport.mode";

fn start(config_json: &str) -> CliNode {
    let dir = scratch_dir("retired-config");
    std::fs::write(dir.join("config.json"), config_json).expect("settings file");
    let key = managed_key_text();
    let config = dir.join("config.json");
    CliNode::spawn(
        dir,
        &[
            "run",
            "--config",
            config.to_str().unwrap(),
            "--key",
            &key,
            "--web-port",
            "0",
            "--set",
            "checks.enabled=false",
            "--no-socks",
        ],
    )
}

#[test]
fn old_config_with_transport_mode_starts_and_warns() {
    // given: a settings file with the retired `transport.mode`
    let json = r#"{"rev": 1, "config": {"version": 1, "transport": {"mode": "relay_only"}}}"#;
    // when: the real binary starts with it
    let mut node = start(json);
    // then: the start phase ends, and the log has the warning
    assert!(
        node.wait_line(READY_LINE, START_LIMIT).is_some(),
        "the node did not finish the start; got {:?}",
        node.seen
    );
    assert!(node.has_line(RETIRED_LINE), "no warning in {:?}", node.seen);
}
