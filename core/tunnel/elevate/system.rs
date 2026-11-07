//! The elevation trait and its implementation for the running system.

use super::command::ElevateError;
use crate::tunnel::HelperArgs;

/// Starts `tunnel-helper` with administrator rights.
pub(crate) trait Elevate {
    /// Returns once the helper is started (and detached) or the user said no. A helper that fails later is seen
    /// through its control channel.
    fn spawn_helper(&self, args: &HelperArgs) -> Result<(), ElevateError>;
}

pub(crate) struct SystemElevate;

impl Elevate for SystemElevate {
    fn spawn_helper(&self, args: &HelperArgs) -> Result<(), ElevateError> {
        let exe = std::env::current_exe().map_err(ElevateError::Os)?;
        spawn(&exe, &args.argv())
    }
}

#[cfg(target_os = "linux")]
use super::linux::spawn;
#[cfg(target_os = "macos")]
use super::macos::spawn;
#[cfg(target_os = "windows")]
use super::windows::spawn;

#[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
fn spawn(_exe: &std::path::Path, _argv: &[String]) -> Result<(), ElevateError> {
    Err(ElevateError::NoAgent)
}
