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

/// The password window, in a child process that the node can end (see `macos_prompt`); `update` says that the
/// service is replaced because the app has a newer version.
pub(super) fn install(update: bool) -> Result<(), ElevateError> {
    super::macos_prompt::install_in_child(update)
}

/// The password window in this process that installs the service for the user of this process. Only the child
/// process of `install` calls it.
pub(super) fn install_here(update: bool) -> Result<(), ElevateError> {
    // SAFETY: `getuid` takes no arguments and cannot fail.
    let uid = unsafe { libc::getuid() };
    let exe = std::env::current_exe().map_err(ElevateError::Os)?;
    let argv = ["tunnel-service", "install", "--user", &uid.to_string()].map(str::to_string);
    super::admin_spawn_install(&exe, &argv, update)
}
