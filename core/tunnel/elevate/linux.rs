//! Linux: as is for root, otherwise `pkexec` (polkit asks the user).

#![cfg(target_os = "linux")]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc;
use std::time::Duration;

use super::command::{linux_plan, pkexec_failure, ElevateError};

/// How long to wait for `pkexec` to give up early. It exits at once without an agent (127) and after the dialog
/// is dismissed (126); an authorized helper keeps running, so no exit within this time reads as started. A "no"
/// given later than this is seen by the node as a helper that never answered.
const EARLY_EXIT: Duration = Duration::from_secs(3);

pub(super) fn spawn(exe: &Path, argv: &[String]) -> Result<(), ElevateError> {
    let plan = linux_plan(exe, argv, is_root(), find_pkexec)?;
    let mut child = Command::new(&plan.program)
        .args(&plan.args)
        .spawn()
        .map_err(ElevateError::Os)?;
    let (tx, rx) = mpsc::channel();
    // The thread reaps the child whenever it ends.
    std::thread::spawn(move || {
        let _ = tx.send(child.wait());
    });
    match rx.recv_timeout(EARLY_EXIT) {
        Ok(status) => finished(
            status.map_err(ElevateError::Os)?.code(),
            plan.program == exe,
        ),
        Err(_) => Ok(()),
    }
}

fn finished(code: Option<i32>, direct: bool) -> Result<(), ElevateError> {
    match (direct, pkexec_failure(code)) {
        (false, Some(e)) => Err(e),
        _ => Ok(()),
    }
}

fn is_root() -> bool {
    // SAFETY: `geteuid` has no preconditions and cannot fail.
    unsafe { libc::geteuid() == 0 }
}

fn find_pkexec() -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|d| d.join("pkexec"))
        .find(|p| p.is_file())
}
