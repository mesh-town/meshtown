//! Windows: the node asks the tunnel service (one for the machine, running with system rights) through its named
//! pipe instead of starting a helper with a UAC window each time. The window is shown once, to install the
//! service. What decides the next move is pure and tested on every host; the system calls are in `service_sys`.

// The Windows build uses all of it, the others only the tested parts.
#![allow(dead_code)]

use std::io;
use std::path::Path;

use super::command::ElevateError;
use super::late::LateRefusal;
use super::system::Elevate;
use crate::tunnel::HelperArgs;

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
        (Open { server }, Running(pid)) if server == pid => Step::Send,
        (Open { .. }, Starting) => Step::Wait,
        (Open { .. }, _) => Step::Fail,
        (Denied, _) | (Missing | Busy, Stopped | Absent) => install_once(installed),
        (Missing | Busy, Running(_) | Starting) => Step::Wait,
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
    let Some((socks, file)) = args.run_parts() else {
        let why = "the service has nothing to restore";
        return Err(ElevateError::Os(io::Error::other(why)));
    };
    let body = serde_json::json!({ "socks": socks, "apps": apps_in(file) });
    Ok(format!("start {body}"))
}

/// Starts the tunnel through the service, installing it first (one UAC window) when it is not there.
pub(crate) struct ServiceStart;

impl Elevate for ServiceStart {
    fn spawn_helper(&self, args: &HelperArgs) -> Result<LateRefusal, ElevateError> {
        let line = request_for(args)?;
        start_through_service(&line).map(|()| LateRefusal::none())
    }
}

#[cfg(windows)]
pub(crate) use super::service_sys::{ask, start_through_service};

/// The service exists only on Windows.
#[cfg(not(windows))]
fn start_through_service(_line: &str) -> Result<(), ElevateError> {
    Err(ElevateError::NoAgent)
}

/// The answer of the service to `cmd`.
#[cfg(not(windows))]
pub(crate) async fn ask(
    _cmd: crate::tunnel::client::Cmd,
) -> anyhow::Result<crate::tunnel::client::Reply> {
    anyhow::bail!("the tunnel service exists only on Windows")
}
