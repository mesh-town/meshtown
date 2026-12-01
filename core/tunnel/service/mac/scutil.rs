//! The one way the tunnel runs `scutil`: input on stdin, no shell, and a wait that ends in a kill.

use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use anyhow::Context;

/// The tool that reads and writes the dynamic store of the system.
pub(in crate::tunnel) const SCUTIL: &str = "/usr/sbin/scutil";

/// How long `scutil` may take to answer.
pub(in crate::tunnel) const WAIT: Duration = Duration::from_secs(2);

/// Runs `scutil` with `input` on its stdin; what it printed, or an error when it fails or is silent for `WAIT`.
/// Blocks for up to the wait.
pub(in crate::tunnel) fn run(args: &[&str], input: &str) -> anyhow::Result<String> {
    output_within(SCUTIL, args, input, WAIT)
}

/// `program` is run with `input` on its stdin; one that is still running after `wait` is killed and is an error.
pub(super) fn output_within(
    program: &str,
    args: &[&str],
    input: &str,
    wait: Duration,
) -> anyhow::Result<String> {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .with_context(|| format!("run {program}"))?;
    let mut pipe = child.stdout.take().context("no output pipe")?;
    let reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = pipe.read_to_end(&mut bytes);
        bytes
    });
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(input.as_bytes());
    }
    let status = wait_for(&mut child, wait);
    let bytes = reader.join().unwrap_or_default();
    anyhow::ensure!(status?, "{program} failed or did not answer in time");
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Whether the child ended well within `wait`; a child still running then is killed and reaped.
fn wait_for(child: &mut std::process::Child, wait: Duration) -> anyhow::Result<bool> {
    let end = Instant::now() + wait;
    loop {
        if let Some(status) = child.try_wait().context("wait for the child")? {
            return Ok(status.success());
        }
        if Instant::now() >= end {
            let _ = child.kill();
            let _ = child.wait();
            return Ok(false);
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[cfg(test)]
#[path = "scutil_tests.rs"]
mod tests;
