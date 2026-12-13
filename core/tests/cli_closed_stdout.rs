//! A running node must survive a closed stdout (`meshtown run | head`): the release build aborts on a panic,
//! and `println!` panics on a broken pipe.
//! What it doesn't do: it doesn't check stderr or SIGPIPE.
#![cfg(unix)]

use std::process::{Command, Stdio};
use std::time::Duration;

#[path = "common/cli_node.rs"]
mod cli_node;
use cli_node::{managed_key_text, scratch_dir};

/// How long the node must stay alive after its stdout is gone.
const ALIVE_FOR: Duration = Duration::from_secs(4);

#[test]
fn node_stays_alive_when_stdout_is_closed() {
    // given: a node started with a stdout pipe, and the read end dropped at once
    let dir = scratch_dir("closed-stdout");
    let key = managed_key_text();
    let mut child = Command::new(env!("CARGO_BIN_EXE_meshtown"))
        .args(["run", "--key", &key, "--no-config", "--web-port", "0"])
        .args(["--set", "checks.enabled=false", "--no-socks"])
        .env("TOWNJUMP_BOOTSTRAP", "127.0.0.1:9")
        .env("HOME", &dir)
        .env("XDG_CONFIG_HOME", &dir)
        .env("APPDATA", &dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("start meshtown");
    drop(child.stdout.take());

    // when: the node writes its start lines into the broken pipe
    std::thread::sleep(ALIVE_FOR);

    // then: it is still running
    let exited = child.try_wait().expect("poll the node");
    let _ = child.kill();
    let _ = child.wait();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(exited.is_none(), "the node stopped: {exited:?}");
}
