//! macOS: what `service_unix_sys` asks of the system that differs from Linux: the daemon manager and the window.

use super::command::ElevateError;
use crate::tunnel::service::proto::{LABEL, PLIST};
use crate::tunnel::service::unix::launchctl::Launchctl;
use crate::tunnel::service::unix::timed::listed;

/// The file of the daemon on disk: the property list.
pub(super) const UNIT_FILE: &str = PLIST;

/// The daemon manager lists the daemon as loaded (`launchctl print`). A `print` that does not answer counts as
/// loaded; any other error counts as not loaded.
pub(super) fn daemon_loaded() -> bool {
    listed(Launchctl::SYSTEM.loaded(LABEL))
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
