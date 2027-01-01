//! The rights of the settings folder: creating it for its owner only and checking a folder that exists.

use std::path::Path;

#[cfg(unix)]
use crate::node::output::{say, NET_NAME};

/// If the directory exists, warns when it is open to more than its owner; if not, creates it
/// (with mode `0700` on Unix).
pub(super) fn ensure_dir(dir: &Path) -> std::io::Result<()> {
    if dir.is_dir() {
        warn_loose_dir(dir);
        return Ok(());
    }
    create_private_dir(dir)
}

#[cfg(unix)]
fn warn_loose_dir(dir: &Path) {
    use std::os::unix::fs::PermissionsExt;
    if let Ok(md) = std::fs::metadata(dir) {
        let mode = md.permissions().mode() & 0o777;
        if mode & 0o077 != 0 {
            say(
                "config",
                format!(
                    "directory {} is accessible to more than its owner (mode 0{mode:o}) and holds the network key {NET_NAME}; set it to 0700",
                    dir.display()
                ),
            );
        }
    }
}

#[cfg(not(unix))]
fn warn_loose_dir(_dir: &Path) {}

/// `pub(crate)`: also used by the slot store (`slot_store/aside.rs`).
#[cfg(unix)]
pub(crate) fn create_private_dir(dir: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)
}

#[cfg(not(unix))]
pub(crate) fn create_private_dir(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)
}
