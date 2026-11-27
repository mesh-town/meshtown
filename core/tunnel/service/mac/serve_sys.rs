//! The system calls of the service socket: the socket file, who is at the other end of a connection.

use std::os::fd::AsRawFd;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use tokio::net::{UnixListener, UnixStream};

/// The mode of the socket file: anybody may connect, the service decides who is let in.
const SOCKET_MODE: u32 = 0o666;

/// The socket at `path`: a file left by an earlier run is removed first; anybody may connect.
pub(super) fn bind(path: &Path) -> std::io::Result<UnixListener> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    let listener = UnixListener::bind(path)?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(SOCKET_MODE))?;
    Ok(listener)
}

/// The user and the process at the other end of the connection; none if the system cannot say.
pub(super) fn peer(stream: &UnixStream) -> Option<(u32, u32)> {
    let fd = stream.as_raw_fd();
    let (mut uid, mut gid) = (0 as libc::uid_t, 0 as libc::gid_t);
    // SAFETY: `fd` is the open socket of `stream`; the out pointers are valid for the call.
    if unsafe { libc::getpeereid(fd, &mut uid, &mut gid) } != 0 {
        return None;
    }
    let mut pid: libc::pid_t = 0;
    let mut size = std::mem::size_of::<libc::pid_t>() as libc::socklen_t;
    let out = (&mut pid as *mut libc::pid_t).cast::<libc::c_void>();
    // SAFETY: `fd` is open; `out` points at `size` bytes that live through the call.
    let got = unsafe { libc::getsockopt(fd, libc::SOL_LOCAL, libc::LOCAL_PEERPID, out, &mut size) };
    (got == 0 && pid > 0).then_some((uid, pid as u32))
}
