//! One tray per configuration folder: the lock file `tray.lock` and the request file `tray.show`.
//!
//! A second tray process that finds the lock taken asks the first one to show the window through
//! `tray.show` and exits. The first tray removes the file on a short timer and acts as for a click on
//! "Open".

use std::path::Path;
use std::time::Duration;

use crate::config::config_file::{create_private_dir, FileLock};

use super::TrayCmd;

const LOCK_NAME: &str = "tray.lock";
const SHOW_NAME: &str = "tray.show";
/// How often the first tray looks for the request file.
pub(crate) const SHOW_POLL: Duration = Duration::from_millis(500);

/// What a starting tray does next.
pub(crate) enum Entry {
    /// This process is the tray. The lock (if the system has one) lives as long as the value.
    Run(Option<FileLock>),
    /// Another tray runs here; this process exits with code 0.
    Exit,
}

/// Takes the tray lock in `dir`. Taken already: `open` asks the other tray to show its window.
/// Taken now: removes a request file left by an earlier run.
pub(crate) fn enter(dir: &Path, open: bool) -> Entry {
    // First start after an install: the folder does not exist yet.
    if create_private_dir(dir).is_err() {
        return Entry::Run(None);
    }
    match FileLock::exclusive(&dir.join(LOCK_NAME), Duration::ZERO) {
        Ok(lock) => {
            let _ = std::fs::remove_file(dir.join(SHOW_NAME));
            Entry::Run(lock)
        }
        Err(e) if e.kind() == std::io::ErrorKind::TimedOut => {
            if open {
                let _ = std::fs::write(dir.join(SHOW_NAME), b"");
            }
            Entry::Exit
        }
        // No folder or no rights: work without the lock, as the settings file does.
        Err(_) => Entry::Run(None),
    }
}

/// One look at the request file: when it exists, removes it and asks the tray to open its page.
pub(crate) fn poll_show(dir: &Path, send: &dyn Fn(TrayCmd)) {
    if std::fs::remove_file(dir.join(SHOW_NAME)).is_ok() {
        send(TrayCmd::Menu(super::MENU_OPEN.to_string()));
    }
}

/// Looks at the request file on its own thread: the node poll is too slow for a click.
pub(crate) fn spawn_show_watcher(dir: std::path::PathBuf, send: impl Fn(TrayCmd) + Send + 'static) {
    let spawned = std::thread::Builder::new()
        .name("tray-show".into())
        .spawn(move || loop {
            std::thread::sleep(SHOW_POLL);
            poll_show(&dir, &send);
        });
    if let Err(e) = spawned {
        super::log_tray(&format!("show requests are not watched: {e}"));
    }
}

#[cfg(test)]
#[path = "single_tests.rs"]
mod tests;
