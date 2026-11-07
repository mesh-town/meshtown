//! Linux: as is for root, otherwise `pkexec` (polkit asks the user).

#![cfg(target_os = "linux")]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc;
use std::time::Duration;

use super::command::{
    linux_plan, pick_pkexec, pkexec_failure, window_outcome, ElevateError, PKEXEC_PATHS,
};
use super::late::LateRefusal;

/// How long to wait for `pkexec` to give up early. It exits at once without an agent (127) and after the dialog
/// is dismissed (126); an authorized helper keeps running, so no exit within this time reads as started. A "no"
/// given later than this arrives through the returned `LateRefusal`.
const EARLY_EXIT: Duration = Duration::from_secs(3);

pub(super) fn spawn(exe: &Path, argv: &[String]) -> Result<LateRefusal, ElevateError> {
    let plan = linux_plan(exe, argv, is_root(), find_pkexec)?;
    let mut child = Command::new(&plan.program)
        .args(&plan.args)
        .spawn()
        .map_err(ElevateError::Os)?;
    let direct = plan.program == exe;
    let (tx, rx) = mpsc::channel();
    let (late_tx, late) = LateRefusal::channel();
    // The thread reaps the child whenever it ends; an end after the early window is a late answer.
    std::thread::spawn(move || {
        let code = child.wait().map(|s| s.code());
        if let Err(mpsc::SendError(late_code)) = tx.send(code) {
            report_late(late_code, direct, late_tx);
        }
    });
    let exit = match rx.recv_timeout(EARLY_EXIT) {
        Ok(status) => Some(status.map_err(ElevateError::Os)?),
        Err(_) => None,
    };
    drop(rx);
    window_outcome(exit, direct).map(|()| late)
}

/// The window has passed: a refusal of `pkexec` is sent on, anything else needs no word.
fn report_late(
    code: std::io::Result<Option<i32>>,
    direct: bool,
    late: tokio::sync::oneshot::Sender<ElevateError>,
) {
    let failure = code.ok().and_then(pkexec_failure);
    if let (false, Some(error)) = (direct, failure) {
        let _ = late.send(error);
    }
}

fn is_root() -> bool {
    // SAFETY: `geteuid` has no preconditions and cannot fail.
    unsafe { libc::geteuid() == 0 }
}

fn find_pkexec() -> Option<PathBuf> {
    pick_pkexec(&PKEXEC_PATHS, |p| p.is_file())
}
