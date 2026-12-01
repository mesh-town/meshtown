//! Stopping a real `meshtown run` process on SIGTERM (unix only): the process prints
//! "received stop signal" (to stdout, through `say`) and exits with code 0 within `EXIT_LIMIT`.
//!
//! What it does: starts the binary as in `core/tests/run_first_start.rs` (no settings file,
//! no checks and no SOCKS, `TOWNJUMP_BOOTSTRAP` pointing at a closed port), waits for the line that the node prints
//! once the start phase is over (the web page address is printed earlier, while the transports are still binding),
//! then sends `kill -TERM <pid>` (there is no `libc` in the dev-dependencies). `EXIT_LIMIT` therefore measures
//! only the stop of a running node, not the rest of the start. A second test sends SIGTERM while the start is
//! still under way (the page address is out, the transports are not) and expects a quick exit that never
//! prints the end-of-start line.
//! What it doesn't do: it doesn't check the tray or SIGINT.
//! Links: `core/node/host/signal.rs` (`spawn_stop_signal`).
#![cfg(unix)]

use std::time::{Duration, Instant};

#[path = "common/cli_node.rs"]
mod cli_node;
use cli_node::{managed_key_text, scratch_dir, CliNode};

/// The time from SIGTERM to the process exit.
const EXIT_LIMIT: Duration = Duration::from_secs(5);
/// The time from SIGTERM to the process exit when the signal arrives during the start phase.
const START_STOP_LIMIT: Duration = Duration::from_secs(2);
/// The time from launch to the end of the start phase.
const START_LIMIT: Duration = Duration::from_secs(30);

/// The line the node prints at the end of its start phase.
const READY_LINE: &str = "serving as exit for members";
/// The line the start phase prints once the transports are bound; an interrupted start never prints it.
const TRANSPORTS_LINE: &str = "transports:";
/// The line with the web page address, printed while the transports are still binding.
const PAGE_LINE: &str = "http://";

/// Starts `run` with the given settings-file and page-port arguments after the common ones.
fn start_with(dir: std::path::PathBuf, place: &[&str]) -> CliNode {
    let key = managed_key_text();
    CliNode::spawn(
        dir,
        &[
            &["run", "--key", &key][..],
            place,
            &["--set", "checks.enabled=false", "--no-socks"],
        ]
        .concat(),
    )
}

fn start() -> CliNode {
    start_with(scratch_dir("sigterm"), &["--no-config", "--web-port", "0"])
}

/// The exit code and the wait time; `None` — did not exit within `limit`.
fn wait_exit(node: &mut CliNode, limit: Duration) -> Option<(i32, Duration)> {
    let start = Instant::now();
    let st = node.wait_exit(limit)?;
    Some((st.code().unwrap_or(-1), start.elapsed()))
}

#[test]
fn sigterm_stops_node_with_zero_exit_and_message() {
    // given: a running node: the start phase is over (this line comes after the transports are bound)
    let mut node = start();
    assert!(
        node.wait_line(READY_LINE, START_LIMIT).is_some(),
        "the node did not finish starting: {:#?}",
        node.seen
    );

    // when: we send SIGTERM
    node.sigterm();
    let exit = wait_exit(&mut node, EXIT_LIMIT);
    node.drain();

    // then: exit with code 0 in time and a line in stdout
    let (code, took) = exit.unwrap_or_else(|| {
        panic!(
            "did not exit within {EXIT_LIMIT:?}; output: {:#?}",
            node.seen
        )
    });
    eprintln!("stop on SIGTERM: code {code}, {took:?}");
    assert_eq!(code, 0, "exit code; output: {:#?}", node.seen);
    assert!(
        node.has_line("received stop signal"),
        "no stop line: {:#?}",
        node.seen
    );
}

#[test]
fn sigterm_during_start_exits_quickly_with_zero_and_message() {
    // given: a node in the middle of its start: the page address is out, the transports are not
    let mut node = start();
    assert!(
        node.wait_line(PAGE_LINE, START_LIMIT).is_some(),
        "no page address: {:#?}",
        node.seen
    );
    assert!(
        !node.has_line(TRANSPORTS_LINE),
        "start ended before SIGTERM: {:#?}",
        node.seen
    );

    // when: we send SIGTERM
    node.sigterm();
    let exit = wait_exit(&mut node, START_STOP_LIMIT);
    node.drain();

    // then: exit with code 0 in time, the stop line is printed, the start was not waited for
    let (code, took) = exit.unwrap_or_else(|| {
        panic!(
            "did not exit within {START_STOP_LIMIT:?}; output: {:#?}",
            node.seen
        )
    });
    eprintln!("stop on SIGTERM during the start: code {code}, {took:?}");
    assert_eq!(code, 0, "exit code; output: {:#?}", node.seen);
    assert!(
        node.has_line("received stop signal"),
        "no stop line: {:#?}",
        node.seen
    );
    assert!(
        !node.has_line(TRANSPORTS_LINE),
        "the process waited for the start to end: {:#?}",
        node.seen
    );
}

#[test]
fn sigterm_right_after_the_first_line_exits_with_zero() {
    // given: a settings directory with a token and a silent foreign listener on the page port, so the start
    // spends about a second probing that port before the host takes over
    let silent = std::net::TcpListener::bind("127.0.0.1:0").expect("port");
    let port = silent.local_addr().unwrap().port().to_string();
    let dir = scratch_dir("sigterm-early");
    std::fs::write(dir.join("web-token"), "probe-token\n").expect("token");
    let config = dir.join("config.json");
    let mut node = start_with(
        dir,
        &["--config", config.to_str().unwrap(), "--web-port", &port],
    );
    assert!(
        node.wait_line("meshtown ", START_LIMIT).is_some(),
        "no first line: {:#?}",
        node.seen
    );

    // when: SIGTERM comes right after the first line
    node.sigterm();
    let exit = wait_exit(&mut node, START_STOP_LIMIT);
    node.drain();

    // then: a clean exit with the stop line
    let (code, _) = exit.unwrap_or_else(|| panic!("did not exit; output: {:#?}", node.seen));
    assert_eq!(code, 0, "exit code; output: {:#?}", node.seen);
    assert!(
        node.has_line("received stop signal"),
        "no stop line: {:#?}",
        node.seen
    );
    drop(silent);
}
