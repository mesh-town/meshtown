//! The rights of the settings folder: creating it for its owner only and checking a folder that exists.

use std::path::{Path, PathBuf};

use super::path::{current_env, standard_path};

#[cfg(unix)]
use crate::node::output::{say, NET_NAME};

/// If the directory exists, checks its rights; if not, creates it (with mode `0700` on Unix).
pub(super) fn ensure_dir(dir: &Path) -> std::io::Result<()> {
    ensure_dir_with(dir, standard_dir().as_deref())
}

/// The folder of the standard settings file; none without a home directory.
fn standard_dir() -> Option<PathBuf> {
    let env = current_env();
    let file = standard_path(&env.as_path_env()).ok()?;
    file.parent().map(Path::to_path_buf)
}

/// `standard` is the only folder that Mesh Town closes on its own: another one may be shared.
fn ensure_dir_with(dir: &Path, standard: Option<&Path>) -> std::io::Result<()> {
    if !dir.is_dir() {
        return create_private_dir(dir);
    }
    if standard != Some(dir) || !close_dir(dir) {
        warn_loose_dir(dir);
    }
    Ok(())
}

/// Takes the rights of others from a loose folder through an open handle, never through a link. The owner
/// keeps the rights it had. `false` — not done, the caller warns.
#[cfg(unix)]
fn close_dir(dir: &Path) -> bool {
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    let mut opts = std::fs::OpenOptions::new();
    opts.read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_DIRECTORY);
    let Ok(folder) = opts.open(dir) else {
        return false;
    };
    let Ok(md) = folder.metadata() else {
        return false;
    };
    let mode = md.permissions().mode() & 0o777;
    if mode & 0o077 == 0 {
        return true;
    }
    let owner_mode = mode & 0o700;
    let owner_only = std::fs::Permissions::from_mode(owner_mode);
    if folder.set_permissions(owner_only).is_err() {
        return false;
    }
    say(
        "config",
        format!(
            "directory {} was open to more than its owner; Mesh Town set it to 0{owner_mode:o}",
            dir.display()
        ),
    );
    true
}

#[cfg(not(unix))]
fn close_dir(_dir: &Path) -> bool {
    false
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

#[cfg(all(test, unix))]
#[path = "private_dir_tests.rs"]
mod tests;
