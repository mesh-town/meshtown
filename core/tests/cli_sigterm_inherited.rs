//! A `meshtown run` process that inherits blocked or ignored stop signals from its parent (a shell wrapper, a
//! service manager) still stops on SIGTERM: it prints "received stop signal" and exits with code 0.
//!
//! What it does: starts the binary like `core/tests/cli_sigterm.rs`, but with SIGTERM blocked in the signal mask
//! (or set to ignored) before `exec`, waits for the end of the start phase, sends SIGTERM.
//! What it doesn't do: no SIGINT, no tray.
//! Links: `core/cli/stop_signals.rs`.
#![cfg(any(target_os = "macos", target_os = "linux"))]

use std::os::unix::process::CommandExt;
use std::time::Duration;

#[path = "common/cli_node.rs"]
mod cli_node;
use cli_node::{managed_key_text, scratch_dir, CliNode};

const EXIT_LIMIT: Duration = Duration::from_secs(5);
const START_LIMIT: Duration = Duration::from_secs(30);
const READY_LINE: &str = "serving as exit for members";

/// How the parent leaves SIGTERM for the child.
#[derive(Clone, Copy)]
enum Inherited {
    Blocked,
    Ignored,
}

fn start(inherited: Inherited) -> CliNode {
    let key = managed_key_text();
    CliNode::spawn_with(
        scratch_dir("sigterm-inherited"),
        &[
            "run",
            "--no-config",
            "--key",
            &key,
            "--web-port",
            "0",
            "--set",
            "checks.enabled=false",
            "--no-socks",
        ],
        |command| {
            // SAFETY: the closure only calls async-signal-safe libc functions.
            unsafe {
                command.pre_exec(move || {
                    inherit(inherited);
                    Ok(())
                });
            }
        },
    )
}

fn inherit(inherited: Inherited) {
    // SAFETY: plain libc calls on a zeroed, then initialised, signal set.
    unsafe {
        match inherited {
            Inherited::Ignored => {
                libc::signal(libc::SIGTERM, libc::SIG_IGN);
            }
            Inherited::Blocked => {
                let mut set: libc::sigset_t = std::mem::zeroed();
                libc::sigemptyset(&mut set);
                libc::sigaddset(&mut set, libc::SIGTERM);
                libc::pthread_sigmask(libc::SIG_BLOCK, &set, std::ptr::null_mut());
            }
        }
    }
}

fn stops_on_sigterm(inherited: Inherited) {
    // given: a running node whose parent left SIGTERM blocked or ignored
    let mut node = start(inherited);
    assert!(
        node.wait_line(READY_LINE, START_LIMIT).is_some(),
        "the node did not finish starting: {:#?}",
        node.seen
    );

    // when: we send SIGTERM
    node.sigterm();
    let exit = node.wait_exit(EXIT_LIMIT);
    node.drain();

    // then: it stops with code 0 and says why
    let code = exit.map(|st| st.code().unwrap_or(-1)).unwrap_or_else(|| {
        panic!(
            "did not exit within {EXIT_LIMIT:?}; output: {:#?}",
            node.seen
        )
    });
    assert_eq!(code, 0, "exit code; output: {:#?}", node.seen);
    assert!(
        node.has_line("received stop signal"),
        "no stop line: {:#?}",
        node.seen
    );
}

#[test]
fn sigterm_blocked_by_the_parent_still_stops_the_node() {
    stops_on_sigterm(Inherited::Blocked);
}

#[test]
fn sigterm_ignored_by_the_parent_still_stops_the_node() {
    stops_on_sigterm(Inherited::Ignored);
}
