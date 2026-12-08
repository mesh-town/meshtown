//! macOS: what `service_unix_sys` asks of the system that differs from Linux: the daemon manager and the window.

use std::process::{Command, Stdio};

use super::command::ElevateError;
use crate::tunnel::service::proto::{LABEL, PLIST};

/// The file of the daemon on disk: the property list.
pub(super) const UNIT_FILE: &str = PLIST;

/// The daemon manager lists the daemon as loaded (`launchctl print`).
pub(super) fn daemon_loaded() -> bool {
    Command::new("/bin/launchctl")
        .args(["print", &format!("system/{LABEL}")])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// The password window that installs the service for the user of this process; `update` says that the service
/// is replaced because the app has a newer version.
pub(super) fn install(update: bool) -> Result<(), ElevateError> {
    // SAFETY: `getuid` takes no arguments and cannot fail.
    let uid = unsafe { libc::getuid() };
    let exe = std::env::current_exe().map_err(ElevateError::Os)?;
    let argv = ["tunnel-service", "install", "--user", &uid.to_string()].map(str::to_string);
    match update {
        true => super::admin_spawn_update(&exe, &argv),
        false => super::admin_spawn(&exe, &argv),
    }
}
