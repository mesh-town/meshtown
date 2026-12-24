//! Windows (macOS and Linux: `service_unix`): the node asks the tunnel service (one for the machine, running with system rights) through its named
//! pipe instead of starting a helper with a UAC window each time. The window is shown once, to install the
//! service. What decides the next move is pure and tested on every host; the system calls are in `service_sys`.

// The Windows build uses all of it, the others only the tested parts.
#![allow(dead_code)]

use std::io;
use std::path::Path;
use std::time::Duration;

use super::command::ElevateError;
use super::late::LateRefusal;
use super::system::Elevate;
use crate::tunnel::client::parse_reply;
use crate::tunnel::service::policy::under;
use crate::tunnel::HelperArgs;

/// How long the service gets to come up, from the start and again after the install; how often to look.
pub(crate) const WAIT: Duration = Duration::from_secs(20);
pub(crate) const WAIT_STEP: Duration = Duration::from_millis(500);
pub(crate) const NOT_SERVICE: &str = "the pipe is not served by the tunnel service";
pub(crate) const NOT_STARTED: &str = "the virtual network service did not start";
pub(crate) const OUTSIDE_PROGRAM_FILES: &str =
    "Mesh Town must be in Program Files to turn on the virtual \
     network. Install it with the installer, or move its folder into Program Files";

const ERROR_ACCESS_DENIED: i32 = 5;
const ERROR_PIPE_BUSY: i32 = 231;

/// What opening the pipe came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PipeOpen {
    /// Open; `server` is the process that serves it.
    Open { server: u32 },
    /// Every instance is in use right now.
    Busy,
    /// There is no such pipe.
    Missing,
    /// The pipe is there and does not let this user in.
    Denied,
}

/// The service in the service manager.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ServiceState {
    /// `RUNNING`, in the process with this id.
    Running(u32),
    /// `START_PENDING`.
    Starting,
    /// Any other state of an installed service.
    Stopped,
    /// Not installed, or not to be looked at.
    Absent,
}

/// The next move of a start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    /// Send the request through the open pipe.
    Send,
    /// Look again in a moment.
    Wait,
    /// Install the service (the UAC window).
    Install,
    /// Not the service on the other end: the request is not sent.
    Fail,
}

/// The next move, given the pipe, the service and whether the install was already asked for.
pub(crate) fn next_step(pipe: PipeOpen, service: ServiceState, installed: bool) -> Step {
    use PipeOpen::{Busy, Denied, Missing, Open};
    use ServiceState::{Absent, Running, Starting, Stopped};
    match (pipe, service) {
        (Open { server }, Running(pid)) if server == pid && pid != 0 => Step::Send,
        (Open { .. }, Starting) => Step::Wait,
        (Open { .. }, _) => Step::Fail,
        (Denied, _) | (Missing | Busy, Stopped | Absent) => install_once(installed),
        (Missing | Busy, Running(_) | Starting) => Step::Wait,
    }
}

/// Pause between opens of a busy pipe, and how many opens in all (about a second).
/// Another process opening the pipe in a burst keeps every instance busy for a moment;
/// that must not look like a service that stopped answering.
pub(crate) const BUSY_PAUSE: Duration = Duration::from_millis(50);
pub(crate) const BUSY_TRIES: u32 = 20;

/// Opens the pipe, and opens it again after `BUSY_PAUSE` while it is busy, up to `BUSY_TRIES` opens.
/// Another process opening the pipe in a burst must not look like a service that stopped answering.
/// Any other answer comes back at once.
pub(crate) async fn open_patiently<C>(
    mut open: impl FnMut() -> (PipeOpen, Option<C>),
) -> (PipeOpen, Option<C>) {
    for _ in 1..BUSY_TRIES {
        match open() {
            (PipeOpen::Busy, _) => tokio::time::sleep(BUSY_PAUSE).await,
            other => return other,
        }
    }
    open()
}

/// What a failed open of the pipe means, by its OS error code.
pub(crate) fn refusal(code: Option<i32>) -> PipeOpen {
    match code {
        Some(ERROR_PIPE_BUSY) => PipeOpen::Busy,
        Some(ERROR_ACCESS_DENIED) => PipeOpen::Denied,
        _ => PipeOpen::Missing,
    }
}

/// The service installs only a program inside Program Files (`tunnel-service install`, exit code 2). The node
/// checks this before the UAC window: for a program outside, the window would install nothing.
pub(crate) fn install_check(exe: &str, program_files: &str) -> Result<(), ElevateError> {
    match under(exe, program_files) {
        true => Ok(()),
        false => Err(os(OUTSIDE_PROGRAM_FILES)),
    }
}

pub(crate) fn os(why: &str) -> ElevateError {
    ElevateError::Os(io::Error::other(why.to_string()))
}

/// The service's answer to `start`: an `{"error":...}` line fails the start.
pub(crate) fn answer_result(text: &str) -> Result<(), ElevateError> {
    parse_reply(text)
        .map(|_| ())
        .map_err(|e| os(&e.to_string()))
}

/// The calls to the system that a start makes.
pub(crate) trait Machine {
    /// Opens the pipe (the open end is kept for `send`) and asks the service manager.
    fn look(&mut self) -> (PipeOpen, ServiceState);
    /// Sends `line` through the end opened by the last `look`.
    fn send(&mut self, line: &str) -> Result<(), ElevateError>;
    /// The UAC window that installs the service.
    fn install(&mut self) -> Result<(), ElevateError>;
    /// Time since the start.
    fn elapsed(&self) -> Duration;
    /// Waits one `WAIT_STEP`.
    fn pause(&mut self);
}

/// Sends `line` (a `start`) to the service, installing it once when it is not there, and waits for it to come up.
pub(crate) fn start_with(m: &mut impl Machine, line: &str) -> Result<(), ElevateError> {
    let mut installed = false;
    let mut deadline = m.elapsed() + WAIT;
    loop {
        let (pipe, service) = m.look();
        match next_step(pipe, service, installed) {
            Step::Send => return m.send(line),
            Step::Fail => return Err(os(NOT_SERVICE)),
            Step::Install => {
                m.install()?;
                installed = true;
                deadline = m.elapsed() + WAIT;
            }
            Step::Wait if m.elapsed() >= deadline => return Err(os(NOT_STARTED)),
            Step::Wait => m.pause(),
        }
    }
}

fn install_once(installed: bool) -> Step {
    match installed {
        true => Step::Wait,
        false => Step::Install,
    }
}

/// The applications of the file `spec.apps`, one per line, without the empty lines; no file, none.
fn apps_in(file: Option<&Path>) -> Vec<String> {
    let text = file
        .and_then(|f| std::fs::read_to_string(f).ok())
        .unwrap_or_default();
    let lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
    lines.map(str::to_string).collect()
}

/// The `start` line of a run; a restore has nothing to ask of the service.
pub(crate) fn request_for(args: &HelperArgs) -> Result<String, ElevateError> {
    let Some((socks, file, hold)) = args.run_parts() else {
        return Err(os("the service has nothing to restore"));
    };
    let mut body = serde_json::json!({ "socks": socks, "apps": apps_in(file) });
    if hold {
        body["hold"] = true.into();
    }
    Ok(format!("start {body}"))
}

/// Starts the tunnel through the service, installing it first (one UAC window) when it is not there.
pub(crate) struct ServiceStart;

impl Elevate for ServiceStart {
    fn spawn_helper(&self, args: &HelperArgs) -> Result<LateRefusal, ElevateError> {
        let line = request_for(args)?;
        // Nothing arrives late: the answer of the service is the whole outcome. (A channel whose sender is gone
        // never resolves; `LateRefusal::none` is not built on Linux.)
        start_through_service(&line).map(|()| LateRefusal::channel().1)
    }

    fn restores(&self) -> bool {
        false
    }

    #[cfg(target_os = "linux")]
    fn cancel_prompt(&self) -> bool {
        super::linux::cancel_prompt()
    }

    #[cfg(target_os = "macos")]
    fn cancel_prompt(&self) -> bool {
        super::macos_prompt::cancel_prompt()
    }
}

#[cfg(windows)]
pub(crate) use super::service_sys::{ask, Sys};

#[cfg(any(target_os = "macos", target_os = "linux"))]
pub(crate) use super::service_unix_sys::{ask, Sys};

/// Sends `line` (a `start`) to the service, installing it with one password or UAC window when it is not there
/// (or, on macOS and Linux, is old), and waits for it to come up. Runs on a thread of its own (`spawn_blocking`), so it may
/// block on the runtime's handle.
#[cfg(any(windows, target_os = "macos", target_os = "linux"))]
pub(crate) fn start_through_service(line: &str) -> Result<(), ElevateError> {
    start_with(&mut Sys::new(), line)
}

/// The service exists only on Windows, macOS and Linux.
#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
fn start_through_service(_line: &str) -> Result<(), ElevateError> {
    Err(ElevateError::NoAgent)
}

/// The answer of the service to `cmd`.
#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
pub(crate) async fn ask(
    _cmd: crate::tunnel::client::Cmd,
) -> anyhow::Result<crate::tunnel::client::Reply> {
    anyhow::bail!("the tunnel service exists only on Windows, macOS and Linux")
}
