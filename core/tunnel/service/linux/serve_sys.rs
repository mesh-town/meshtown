//! The system calls of the service socket on Linux: who is at the other end of a connection.

use tokio::net::UnixStream;

pub(in crate::tunnel::service) use crate::tunnel::service::unix::sys_files::bind;

/// The user and the process at the other end of the connection (`SO_PEERCRED`); none if the system cannot say.
pub(in crate::tunnel::service) fn peer(stream: &UnixStream) -> Option<(u32, u32)> {
    let cred = stream.peer_cred().ok()?;
    let pid = u32::try_from(cred.pid()?).ok().filter(|p| *p > 0)?;
    Some((cred.uid(), pid))
}

#[cfg(test)]
#[path = "serve_sys_tests.rs"]
mod tests;
