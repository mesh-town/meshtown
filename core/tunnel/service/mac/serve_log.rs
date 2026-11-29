//! The log of the service: its stderr goes to a file in the data directory that is kept under a size cap.

use std::fs::{self, File, OpenOptions};
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::io::AsRawFd;
use std::path::Path;
use std::time::Duration;

/// The log file in the data directory.
const LOG_FILE: &str = "service.log";
/// The size from which the log is moved aside and a new one is begun.
const LOG_CAP: u64 = 1 << 20;
/// How often the size of the log is looked at.
const LOG_CHECK: Duration = Duration::from_secs(600);

/// Points stdout and stderr at the log at once, and again whenever the log has grown past the cap.
/// Without the file the streams stay as they were.
pub(super) fn keep(dir: &Path) {
    redirect_to_log(dir);
    let dir = dir.to_path_buf();
    crate::node::output::spawn(async move {
        loop {
            tokio::time::sleep(LOG_CHECK).await;
            if is_full(&dir.join(LOG_FILE)) {
                redirect_to_log(&dir);
            }
        }
    });
}

fn redirect_to_log(dir: &Path) {
    if let Err(e) = open_log(dir, LOG_CAP).and_then(|file| redirect(&file)) {
        tracing::warn!("cannot keep the log of the service in a file: {e}");
    }
}

/// Whether the file has reached the cap: only then it is moved aside and opened afresh.
fn is_full(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|meta| meta.len() >= LOG_CAP)
}

/// Opens the log for appending (private to its owner); a file that has reached `cap` becomes `service.log.1`
/// first, replacing the older one. The directory is not made.
pub(super) fn open_log(dir: &Path, cap: u64) -> std::io::Result<File> {
    let path = dir.join(LOG_FILE);
    if fs::metadata(&path).is_ok_and(|meta| meta.len() >= cap) {
        fs::rename(&path, dir.join(format!("{LOG_FILE}.1")))?;
    }
    OpenOptions::new()
        .append(true)
        .create(true)
        .mode(0o600)
        .open(path)
}

fn redirect(file: &File) -> std::io::Result<()> {
    for target in [1, 2] {
        // SAFETY: both descriptors are valid for the whole call; `dup2` only makes `target` another name for the file.
        if unsafe { libc::dup2(file.as_raw_fd(), target) } < 0 {
            return Err(std::io::Error::last_os_error());
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "serve_log_tests.rs"]
mod tests;
