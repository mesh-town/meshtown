//! Unix: the node asks the tunnel service (a LaunchDaemon on macOS, a systemd unit on Linux, one for the machine) through its local socket. The
//! password window is shown only to install it, or to replace a service that speaks another protocol. What the
//! raw look at the socket means is decided here, purely and on every host; the system calls are in
//! `service_unix_sys`. The moves themselves (`next_step`, `start_with`) are those of Windows.

// The macOS and Linux builds use all of it, the others only the tested parts.
#![allow(dead_code)]

use std::future::Future;
use std::io;

use super::command::ElevateError;
use super::service::{PipeOpen, ServiceState, BUSY_PAUSE, BUSY_TRIES};
use crate::tunnel::service::proto::{NOT_ALLOWED, PROTO};

/// What the service said to `status`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Answer {
    /// Nothing usable (no answer in time, or not a JSON line).
    None,
    /// The service does not serve this user.
    NotAllowed,
    /// The service answered with this protocol version (0 when the line has none).
    Version(u32),
    /// The protocol is ours, but the service has another app version, or none.
    OtherBuild,
}

/// What connecting to the socket came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Peer {
    Missing,
    Denied,
    Connected {
        /// The process that holds the other end.
        pid: u32,
        /// Its effective user.
        euid: u32,
        answer: Answer,
    },
}

/// Everything one look at the system found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Raw {
    pub(crate) peer: Peer,
    /// The daemon is loaded (`launchctl print` on macOS, `systemctl is-active` on Linux succeeded).
    pub(crate) loaded: bool,
    /// The unit file (on macOS, the property list) of the daemon is on disk.
    pub(crate) unit: bool,
}

/// What a failed connect means.
pub(crate) fn refusal(kind: io::ErrorKind) -> Peer {
    match kind {
        io::ErrorKind::PermissionDenied => Peer::Denied,
        _ => Peer::Missing,
    }
}

/// Connects with `open`, and again after `BUSY_PAUSE` while the queue of the socket is full, up to `BUSY_TRIES`
/// tries. A burst of connections from another program must not look like a service that stopped answering.
pub(crate) async fn connect_patiently<T, F>(mut open: impl FnMut() -> F) -> io::Result<T>
where
    F: Future<Output = io::Result<T>>,
{
    for _ in 1..BUSY_TRIES {
        match open().await {
            Err(e) if may_be_full(e.kind()) => tokio::time::sleep(BUSY_PAUSE).await,
            other => return other,
        }
    }
    open().await
}

/// Whether a failed connect may mean a full queue. macOS gives the same error for it as for a socket that nobody
/// serves.
fn may_be_full(kind: io::ErrorKind) -> bool {
    kind == io::ErrorKind::WouldBlock
        || (cfg!(target_os = "macos") && kind == io::ErrorKind::ConnectionRefused)
}

/// The meaning of the service's answer to `status`.
pub(crate) fn answer_of(text: &str) -> Answer {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(text) else {
        return Answer::None;
    };
    if value.get("error").and_then(|e| e.as_str()) == Some(NOT_ALLOWED) {
        return Answer::NotAllowed;
    }
    let proto = value.get("proto").and_then(|p| p.as_u64());
    let proto = proto.and_then(|p| u32::try_from(p).ok()).unwrap_or(0);
    let version = value.get("version").and_then(|v| v.as_str());
    match proto == PROTO && version != Some(env!("CARGO_PKG_VERSION")) {
        true => Answer::OtherBuild,
        false => Answer::Version(proto),
    }
}

/// The root service answered, but it is not of this build: the window says the app was updated.
pub(crate) fn outdated(peer: Peer) -> bool {
    matches!(
        peer,
        Peer::Connected {
            euid: 0,
            answer: Answer::OtherBuild,
            ..
        }
    ) || matches!(peer, Peer::Connected { euid: 0, answer: Answer::Version(v), .. } if v != PROTO)
}

/// The pair `next_step` takes. Only a root process may be the service: a socket held by another user is not it.
pub(crate) fn classify(raw: Raw) -> (PipeOpen, ServiceState) {
    match raw.peer {
        Peer::Connected { pid, euid, .. } if euid != 0 => {
            (PipeOpen::Open { server: pid }, ServiceState::Absent)
        }
        Peer::Connected { pid, answer, .. } => (answered(pid, answer), running(pid, answer)),
        Peer::Denied => (PipeOpen::Denied, ServiceState::Absent),
        Peer::Missing => (PipeOpen::Missing, daemon(raw)),
    }
}

fn answered(pid: u32, answer: Answer) -> PipeOpen {
    match answer {
        Answer::NotAllowed => PipeOpen::Denied,
        Answer::Version(v) if v != PROTO => PipeOpen::Denied,
        Answer::OtherBuild => PipeOpen::Denied,
        _ => PipeOpen::Open { server: pid },
    }
}

fn running(pid: u32, answer: Answer) -> ServiceState {
    match answer {
        Answer::None => ServiceState::Starting,
        _ => ServiceState::Running(pid),
    }
}

/// The daemon when nobody answers at the socket: loaded and coming up, installed and not loaded, or not there.
fn daemon(raw: Raw) -> ServiceState {
    match (raw.loaded, raw.unit) {
        (true, _) => ServiceState::Starting,
        (false, true) => ServiceState::Stopped,
        (false, false) => ServiceState::Absent,
    }
}

/// The check of the folder before the person is asked for a password, without root rights. A folder that this
/// user cannot read is left to the check that root makes during the install.
pub(crate) fn told_before(check: anyhow::Result<()>) -> Result<(), ElevateError> {
    let Err(why) = check else {
        return Ok(());
    };
    let unread = |cause: &(dyn std::error::Error + 'static)| {
        let cause = cause.downcast_ref::<io::Error>();
        cause.is_some_and(|e| e.kind() == io::ErrorKind::PermissionDenied)
    };
    match why.chain().any(unread) {
        true => Ok(()),
        false => Err(ElevateError::NotInstalled(format!("{why:#}"))),
    }
}

/// Shows the password window only when `check` allows the install: after a refusal the person reads why, and
/// types no password.
pub(crate) fn install_checked(
    check: impl FnOnce() -> anyhow::Result<()>,
    window: impl FnOnce() -> Result<(), ElevateError>,
) -> Result<(), ElevateError> {
    told_before(check())?;
    window()
}

#[cfg(test)]
#[path = "service_unix_tests.rs"]
mod tests;
