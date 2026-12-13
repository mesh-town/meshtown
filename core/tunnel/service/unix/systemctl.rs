//! `systemctl` with a time limit.

use std::path::Path;
use std::time::Duration;

use anyhow::Context;

use super::timed::run_timed;

/// How long `is-active` may take.
pub(in crate::tunnel) const QUERY_WAIT: Duration = Duration::from_secs(10);
/// How long an action may take. The unit sets no `TimeoutStartSec` or `TimeoutStopSec`, so systemd uses its own
/// default (90 s); this limit is above it.
pub(in crate::tunnel) const ACTION_WAIT: Duration = Duration::from_secs(120);

const PROGRAMS: [&str; 2] = ["/usr/bin/systemctl", "/bin/systemctl"];

/// The limit for `args`: a query is short, an action may wait for the service.
pub(in crate::tunnel) fn wait_for(args: &[&str]) -> Duration {
    match args.first() {
        Some(&"is-active") => QUERY_WAIT,
        _ => ACTION_WAIT,
    }
}

/// Runs `program` with `args`; true when it exits with code 0. A program that does not answer in `wait` is an error.
pub(in crate::tunnel) fn run_via(
    program: &str,
    args: &[&str],
    wait: Duration,
) -> anyhow::Result<bool> {
    let ran = run_timed(program, args, None, wait).context("cannot run systemctl")?;
    Ok(ran.done)
}

/// Runs `systemctl` with `args` and the limit of `wait_for`. No `systemctl` is an error.
pub(in crate::tunnel) fn systemctl(args: &[&str]) -> anyhow::Result<bool> {
    let program = PROGRAMS
        .iter()
        .find(|p| Path::new(p).is_file())
        .context("cannot find systemctl: the service needs systemd")?;
    run_via(program, args, wait_for(args))
}

#[cfg(test)]
#[path = "systemctl_tests.rs"]
mod tests;
