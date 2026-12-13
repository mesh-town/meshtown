//! A running node must survive a closed stdout and stderr (`meshtown run 2>&1 | head`): the release build aborts
//! on a panic, and `println!` and `eprintln!` panic on a broken pipe.
#![cfg(unix)]

use std::process::{Command, Stdio};
use std::time::Duration;

#[path = "common/cli_node.rs"]
mod cli_node;
use cli_node::{managed_key_text, scratch_dir};

/// How long the node must stay alive after the pipe is gone.
const ALIVE_FOR: Duration = Duration::from_secs(4);

#[test]
fn node_stays_alive_when_stdout_is_closed() {
    stays_alive("closed-stdout", |cmd| {
        cmd.stdout(Stdio::piped()).stderr(Stdio::null())
    });
}

#[test]
fn node_stays_alive_when_stderr_is_closed() {
    stays_alive("closed-stderr", |cmd| {
        // The lines of `trace` make the node write to stderr at once.
        cmd.env("RUST_LOG", "trace")
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
    });
}

/// Starts a node with the streams of `streams`, drops the read ends at once and looks whether it still runs.
fn stays_alive(name: &str, streams: impl Fn(&mut Command) -> &mut Command) {
    // given: a node whose pipe has no reader
    let dir = scratch_dir(name);
    let key = managed_key_text();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_meshtown"));
    cmd.args(["run", "--key", &key, "--no-config", "--web-port", "0"])
        .args(["--set", "checks.enabled=false", "--no-socks"])
        .env("TOWNJUMP_BOOTSTRAP", "127.0.0.1:9")
        .env("HOME", &dir)
        .env("XDG_CONFIG_HOME", &dir)
        .env("APPDATA", &dir)
        .stdin(Stdio::null());
    let mut child = streams(&mut cmd).spawn().expect("start meshtown");
    drop((child.stdout.take(), child.stderr.take()));

    // when: the node writes its start lines into the broken pipe
    std::thread::sleep(ALIVE_FOR);

    // then: it is still running
    let exited = child.try_wait().expect("poll the node");
    let _ = child.kill();
    let _ = child.wait();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(exited.is_none(), "the node stopped: {exited:?}");
}
