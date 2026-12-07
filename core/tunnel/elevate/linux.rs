//! Linux: as is for root, otherwise `pkexec` (polkit asks the user).

#![cfg(target_os = "linux")]

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

use super::command::{
    late_failure, linux_plan, pick_pkexec, run_outcome_stderr, window_outcome, ElevateError, Plan,
    PKEXEC_PATHS,
};
use super::late::LateRefusal;

#[cfg_attr(target_os = "linux", allow(dead_code))] // no caller on Linux: the service starts the tunnel
/// How long to wait for `pkexec` to give up early. It exits at once without an agent (127) and after the dialog
/// is dismissed (126); an authorized helper keeps running, so no exit within this time reads as started. A "no"
/// given later than this arrives through the returned `LateRefusal`.
const EARLY_EXIT: Duration = Duration::from_secs(3);

#[cfg_attr(target_os = "linux", allow(dead_code))] // no caller on Linux: the service starts the tunnel
pub(super) fn spawn(exe: &Path, argv: &[String]) -> Result<LateRefusal, ElevateError> {
    let plan = linux_plan(exe, argv, is_root(), find_pkexec)?;
    let direct = plan.program == exe;
    spawn_plan(plan, direct)
}

/// Runs the program as root (`pkexec` or as is for root) and waits for its end, with no early window: the
/// install of the service ends when this returns. The code of the end is the answer, see `run_outcome`.
pub(crate) fn run(exe: &Path, argv: &[String]) -> Result<(), ElevateError> {
    let plan = linux_plan(exe, argv, is_root(), find_pkexec)?;
    let direct = plan.program == exe;
    run_plan(plan, direct)
}

/// The `pkexec` that waits for the password window, if any: the window closes when this child ends.
static PROMPT: Mutex<Option<Arc<Mutex<Child>>>> = Mutex::new(None);

fn prompt_slot() -> std::sync::MutexGuard<'static, Option<Arc<Mutex<Child>>>> {
    PROMPT.lock().unwrap_or_else(|e| e.into_inner())
}

/// Ends the `pkexec` that waits for the password window. `false`: none waits, or it could not be ended (`EPERM`
/// once `pkexec` has become the root helper).
pub(crate) fn cancel_prompt() -> bool {
    let child = prompt_slot().clone();
    child.is_some_and(|child| kill_child(&child).is_ok())
}

/// Runs the plan on a thread of its own that lives as long as the child (see `spawn_plan` for why).
pub(super) fn run_plan(plan: Plan, direct: bool) -> Result<(), ElevateError> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(run_child(&plan));
    });
    let (code, stderr) = rx
        .recv()
        .map_err(|e| ElevateError::Os(std::io::Error::other(e)))?
        .map_err(ElevateError::Os)?;
    stderr
        .lines()
        .for_each(|line| tracing::info!("pkexec: {line}"));
    run_outcome_stderr(code, &stderr, direct)
}

/// Empties the slot, unless another run has put its own child there since.
fn clear_slot(child: &Arc<Mutex<Child>>) {
    let mut slot = prompt_slot();
    if slot.as_ref().is_some_and(|held| Arc::ptr_eq(held, child)) {
        *slot = None;
    }
}

/// Starts the child, keeps it in `PROMPT` while it runs, and returns its exit code and stderr.
fn run_child(plan: &Plan) -> std::io::Result<(Option<i32>, String)> {
    let mut child = Command::new(&plan.program)
        .args(&plan.args)
        // English text from `pkexec`, so `No authentication agent` is found in any system language.
        .env("LC_ALL", "C")
        .stderr(Stdio::piped())
        .spawn()?;
    let mut pipe = child.stderr.take();
    let reader = std::thread::spawn(move || {
        let mut text = String::new();
        if let Some(pipe) = pipe.as_mut() {
            let _ = std::io::Read::read_to_string(pipe, &mut text);
        }
        text
    });
    let child = Arc::new(Mutex::new(child));
    *prompt_slot() = Some(child.clone());
    let code = wait_child(&child);
    clear_slot(&child);
    let stderr = reader.join().unwrap_or_default();
    Ok((code?, stderr))
}

#[cfg_attr(target_os = "linux", allow(dead_code))] // no caller on Linux: the service starts the tunnel
/// Starts the plan on a thread of its own that lives as long as the child: `pkexec` asks the kernel for a signal
/// when the thread that spawned it ends, and a thread of a blocking pool ends after a short idle time.
pub(super) fn spawn_plan(plan: Plan, direct: bool) -> Result<LateRefusal, ElevateError> {
    let (spawned_tx, spawned_rx) = mpsc::channel();
    let (tx, rx) = mpsc::channel();
    let (late_tx, late) = LateRefusal::channel();
    let cancelled = Arc::new(AtomicBool::new(false));
    let flag = cancelled.clone();
    std::thread::spawn(move || {
        let child = match Command::new(&plan.program).args(&plan.args).spawn() {
            Ok(child) => Arc::new(Mutex::new(child)),
            Err(e) => return drop(spawned_tx.send(Err(e))),
        };
        let _ = spawned_tx.send(Ok(child.clone()));
        // The thread reaps the child whenever it ends; an end after the early window is a late answer.
        let code = wait_child(&child);
        if let Err(mpsc::SendError(late_code)) = tx.send(code) {
            report_late(late_code, direct, flag.load(Ordering::SeqCst), late_tx);
        }
    });
    let child = spawned_rx
        .recv()
        .map_err(|e| ElevateError::Os(std::io::Error::other(e)))?
        .map_err(ElevateError::Os)?;
    let exit = match rx.recv_timeout(EARLY_EXIT) {
        Ok(status) => Some(status.map_err(ElevateError::Os)?),
        Err(_) => None,
    };
    drop(rx);
    // A start that is given up on while the window is open ends `pkexec`, so a late "yes" starts nothing.
    window_outcome(exit, direct).map(|()| {
        late.with_cancel_unless_direct(direct, move || {
            cancelled.store(true, Ordering::SeqCst);
            kill_child(&child).is_ok()
        })
    })
}

/// How often the child is looked at; the lock is free in between, so a kill gets in.
const CHILD_POLL: Duration = Duration::from_millis(100);

/// Waits for the child to end; the exit code (`None` when a signal ended it).
pub(super) fn wait_child(child: &Mutex<Child>) -> std::io::Result<Option<i32>> {
    loop {
        let ended = child.lock().unwrap_or_else(|e| e.into_inner()).try_wait()?;
        if let Some(status) = ended {
            return Ok(status.code());
        }
        std::thread::sleep(CHILD_POLL);
    }
}

/// Ends the child; an error (`EPERM` once `pkexec` has become the root helper) means it could not be ended.
pub(super) fn kill_child(child: &Mutex<Child>) -> std::io::Result<()> {
    child.lock().unwrap_or_else(|e| e.into_inner()).kill()
}

#[cfg_attr(target_os = "linux", allow(dead_code))] // no caller on Linux: the service starts the tunnel
/// The window has passed: a refusal of `pkexec` is sent on, anything else needs no word. `cancelled`: our own kill.
fn report_late(
    code: std::io::Result<Option<i32>>,
    direct: bool,
    cancelled: bool,
    late: tokio::sync::oneshot::Sender<ElevateError>,
) {
    let failure = code.ok().and_then(|code| late_failure(code, cancelled));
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
