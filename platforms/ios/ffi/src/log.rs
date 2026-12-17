//! The node journal file: `node.log` next to the settings file.

use std::path::Path;

/// The journal is cut at the start when it is larger than this.
#[cfg_attr(not(target_os = "ios"), allow(dead_code))]
const MAX_BYTES: u64 = 1024 * 1024;

/// Sends the journal lines (stdout and stderr) to `node.log` next to `config`. Only on iOS: there the process
/// has no console. On other systems it does nothing, so that tests keep their output.
#[cfg(target_os = "ios")]
pub fn redirect(config: &Path) {
    use std::os::fd::AsRawFd;

    let Some(dir) = config.parent() else { return };
    let path = dir.join("node.log");
    let big = std::fs::metadata(&path).is_ok_and(|m| m.len() > MAX_BYTES);
    let mut options = std::fs::OpenOptions::new();
    options.create(true).write(true);
    if big {
        options.truncate(true);
    } else {
        options.append(true);
    }
    let Ok(file) = options.open(&path) else {
        return;
    };
    // SAFETY: `dup2` on valid descriptors; the file stays open until the end of the call.
    unsafe {
        libc::dup2(file.as_raw_fd(), 1);
        libc::dup2(file.as_raw_fd(), 2);
    }
}

#[cfg(not(target_os = "ios"))]
pub fn redirect(_config: &Path) {}
