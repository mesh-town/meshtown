//! `tunnel-service uninstall` on Windows, as decisions over an environment: which step runs for which state of the
//! service, and in which order. The calls of the service manager and of the registry are in
//! `windows/uninstall_sys.rs`; here is only what a test can run on any system.

#![cfg_attr(not(windows), allow(dead_code))]

use anyhow::Context;

use crate::cli::exit::UsageError;

/// What is said when there is no service to remove.
pub(crate) const NOT_INSTALLED: &str = "The tunnel service is not installed. Nothing to remove.";
/// What is said when the service is removed.
pub(crate) const REMOVED: &str = "The tunnel service is removed.";

/// What the service manager says about the service.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Found {
    Absent,
    /// The service manager refuses the person: the terminal has no administrator rights.
    NoRights,
    /// The service is deleted, and the system waits for the last open handle to close.
    Marked,
    Stopped,
    /// Running, or on its way up or down.
    Running,
}

const ERROR_ACCESS_DENIED: i32 = 5;
const ERROR_SERVICE_DOES_NOT_EXIST: i32 = 1060;
const ERROR_SERVICE_MARKED_FOR_DELETE: i32 = 1072;

/// What a failed call of the service manager, by its Windows error code, says about the service.
pub(crate) fn found_for_code(code: i32) -> Option<Found> {
    match code {
        ERROR_SERVICE_DOES_NOT_EXIST => Some(Found::Absent),
        ERROR_ACCESS_DENIED => Some(Found::NoRights),
        ERROR_SERVICE_MARKED_FOR_DELETE => Some(Found::Marked),
        _ => None,
    }
}

/// The world `uninstall` works in.
pub(crate) trait UninstallEnv {
    fn state(&mut self) -> anyhow::Result<Found>;
    fn stop(&mut self) -> anyhow::Result<()>;
    /// Waits for the service to be stopped (up to 15 s).
    fn wait_stopped(&mut self) -> anyhow::Result<()>;
    fn delete(&mut self) -> anyhow::Result<()>;
    /// Deletes the `Parameters` key of the service: the hold record and the user list.
    fn delete_parameters(&mut self) -> anyhow::Result<()>;
}

/// Stops and deletes the service, then deletes its settings. Returns the line to print. Without
/// administrator rights nothing is touched, and the error has exit code 2.
pub(crate) fn uninstall(env: &mut impl UninstallEnv) -> anyhow::Result<&'static str> {
    match env.state()? {
        Found::Absent => return Ok(NOT_INSTALLED),
        Found::NoRights => {
            let why =
                "administrator rights are needed: run the command in a terminal as administrator";
            return Err(UsageError(why.to_string()).into());
        }
        Found::Marked => {}
        Found::Stopped => env.delete()?,
        Found::Running => {
            stop(env)?;
            env.delete()?;
        }
    }
    env.delete_parameters()?;
    Ok(REMOVED)
}

fn stop(env: &mut impl UninstallEnv) -> anyhow::Result<()> {
    env.stop().context("cannot stop the service")?;
    env.wait_stopped().context("cannot stop the service")
}

#[cfg(test)]
#[path = "uninstall_tests.rs"]
mod tests;
