//! Linux: what `service_unix_sys` asks of the system that differs from macOS: systemd and the polkit window.

use std::process::{Command, Stdio};

use super::command::ElevateError;
use crate::tunnel::service::proto::{UNIT, UNIT_NAME};

/// The file of the daemon on disk: the unit file.
pub(super) const UNIT_FILE: &str = UNIT;

/// The daemon manager lists the daemon as active (`systemctl is-active`). No `systemctl` is not active.
pub(super) fn daemon_loaded() -> bool {
    Command::new("systemctl")
        .args(["is-active", "--quiet", UNIT_NAME])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// The polkit window that installs the service for the user of this process; it returns when the install ends.
pub(super) fn install() -> Result<(), ElevateError> {
    // SAFETY: `getuid` takes no arguments and cannot fail.
    let uid = unsafe { libc::getuid() };
    let exe = std::env::current_exe().map_err(ElevateError::Os)?;
    let argv = ["tunnel-service", "install", "--user", &uid.to_string()].map(str::to_string);
    super::admin_run(&exe, &argv)
}
