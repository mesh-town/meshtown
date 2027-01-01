//! macOS: the password window lives in a child process of the node. The node can end the child, and the window
//! closes with it (an Authorization Services window cannot be closed from another thread).
//!
//! The child is the hidden command `tunnel-prompt`. It builds the arguments for the root process itself, so the
//! node cannot ask it to run another program.

#![cfg(target_os = "macos")]

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::command::ElevateError;
use super::prompt_child::{wait_child, PromptSlot};

/// The child that shows the password window, if any.
static PROMPT: PromptSlot = PromptSlot::new();

/// Exit codes of the window process; `0` is a start, other codes are `Os`.
const CODE_REFUSED: i32 = 64;
const CODE_NOT_ACCEPTED: i32 = 65;
const CODE_NO_AGENT: i32 = 66;
const CODE_PARENT_GONE: i32 = 67;
const CODE_OS: i32 = 68;

/// How often the window process looks for the end of the node.
const PARENT_POLL: Duration = Duration::from_millis(500);

/// The arguments of the window process. They carry no program and no arguments of a root process.
pub(super) fn prompt_args(update: bool) -> Vec<String> {
    let mut args = vec!["tunnel-prompt".to_string()];
    if update {
        args.push("--update".to_string());
    }
    args
}

/// The exit code that tells the node how the window ended.
pub(super) fn exit_code(result: &Result<(), ElevateError>) -> i32 {
    match result {
        Ok(()) => 0,
        Err(ElevateError::Refused) => CODE_REFUSED,
        Err(ElevateError::NotAccepted) => CODE_NOT_ACCEPTED,
        Err(ElevateError::NoAgent) => CODE_NO_AGENT,
        Err(ElevateError::Os(_) | ElevateError::NotInstalled(_)) => CODE_OS,
    }
}

/// The answer for an exit code. `None`: a signal ended the process, which is a refusal (the node ended it).
pub(super) fn error_of(code: Option<i32>) -> Result<(), ElevateError> {
    match code {
        Some(0) => Ok(()),
        None | Some(CODE_REFUSED) => Err(ElevateError::Refused),
        Some(CODE_NOT_ACCEPTED) => Err(ElevateError::NotAccepted),
        Some(CODE_NO_AGENT) => Err(ElevateError::NoAgent),
        Some(code) => Err(ElevateError::Os(std::io::Error::other(format!(
            "the window process ended with code {code}"
        )))),
    }
}

/// The node of the window process has ended when its parent process changes.
pub(super) fn parent_gone(start: i32, now: i32) -> bool {
    start != now
}

/// The password window that installs the service, in a child process; `update` says the service is replaced.
pub(super) fn install_in_child(update: bool) -> Result<(), ElevateError> {
    let exe = std::env::current_exe().map_err(ElevateError::Os)?;
    run_child(&exe, &prompt_args(update))
}

/// Ends the child that shows the password window. `false`: none waits.
pub(crate) fn cancel_prompt() -> bool {
    PROMPT.cancel()
}

/// Starts the program, keeps it in `PROMPT` while it runs, and maps its end to the answer.
pub(super) fn run_child(program: &Path, args: &[String]) -> Result<(), ElevateError> {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(ElevateError::Os)?;
    let mut pipe = child.stderr.take();
    let reader = std::thread::spawn(move || {
        let mut text = String::new();
        if let Some(pipe) = pipe.as_mut() {
            let _ = std::io::Read::read_to_string(pipe, &mut text);
        }
        text
    });
    let child = Arc::new(Mutex::new(child));
    PROMPT.set(&child);
    let code = wait_child(&child);
    PROMPT.clear(&child);
    let text = reader.join().unwrap_or_default();
    match error_of(code.map_err(ElevateError::Os)?) {
        Err(ElevateError::Os(_)) if !text.trim().is_empty() => Err(ElevateError::Os(
            std::io::Error::other(text.trim().to_string()),
        )),
        other => other,
    }
}

/// The command `tunnel-prompt`: shows the window in this process, writes the error text to stderr, and gives the
/// exit code for the node. A thread ends the process when the node ends, so the window never outlives it.
pub(crate) fn run_prompt(update: bool) -> i32 {
    watch_parent();
    let result = super::service_unix_mac::install_here(update);
    if let Err(error) = &result {
        let text = match error {
            ElevateError::Os(e) => e.to_string(),
            other => other.to_string(),
        };
        let _ = writeln!(std::io::stderr(), "{text}");
    }
    exit_code(&result)
}

fn parent_pid() -> i32 {
    // SAFETY: `getppid` takes no arguments and cannot fail.
    unsafe { libc::getppid() }
}

fn watch_parent() {
    let start = parent_pid();
    std::thread::spawn(move || loop {
        std::thread::sleep(PARENT_POLL);
        if parent_gone(start, parent_pid()) {
            std::process::exit(CODE_PARENT_GONE);
        }
    });
}
