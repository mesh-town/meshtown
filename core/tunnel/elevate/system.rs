//! The elevation trait and its implementation for the running system.

use super::command::ElevateError;
use super::late::LateRefusal;
use crate::tunnel::HelperArgs;

/// Starts `tunnel-helper` with administrator rights.
pub(crate) trait Elevate: Send + Sync + 'static {
    /// Returns once the helper is started (and detached) or the user said no. A "no" that comes later (Linux: after
    /// the early window) arrives through the returned receiver; a helper that fails otherwise is seen through its
    /// control channel.
    fn spawn_helper(&self, args: &HelperArgs) -> Result<LateRefusal, ElevateError>;

    /// Whether this elevation can run `--restore`. One that cannot (the Windows service) has no state file of its
    /// own and nothing to put back, so a state file left by an earlier helper is only dropped.
    fn restores(&self) -> bool {
        true
    }

    /// Ends the start that waits for the password window; `true` when one was ended. Only Linux and macOS can.
    fn cancel_prompt(&self) -> bool {
        false
    }
}

// Windows and macOS ask the service instead (`ServiceStart`); this elevation is for the other systems.
#[cfg_attr(
    any(windows, target_os = "macos", target_os = "linux"),
    allow(dead_code)
)]
pub(crate) struct SystemElevate;

impl Elevate for SystemElevate {
    fn spawn_helper(&self, args: &HelperArgs) -> Result<LateRefusal, ElevateError> {
        let exe = std::env::current_exe().map_err(ElevateError::Os)?;
        spawn_late(&exe, &args.argv())
    }
}

#[cfg(target_os = "linux")]
use super::linux::spawn as spawn_late;

/// The systems that answer within the call have nothing late.
#[cfg(not(target_os = "linux"))]
#[cfg_attr(
    any(windows, target_os = "macos", target_os = "linux"),
    allow(dead_code)
)]
fn spawn_late(exe: &std::path::Path, argv: &[String]) -> Result<LateRefusal, ElevateError> {
    spawn(exe, argv).map(|()| LateRefusal::none())
}

#[cfg(target_os = "macos")]
use super::macos::spawn;
#[cfg(target_os = "windows")]
use super::windows::spawn;

#[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
fn spawn(_exe: &std::path::Path, _argv: &[String]) -> Result<(), ElevateError> {
    Err(ElevateError::NoAgent)
}
