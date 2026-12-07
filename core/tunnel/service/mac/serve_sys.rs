//! The system calls of the service socket on macOS: who is at the other end of a connection.

use std::os::fd::AsRawFd;

use tokio::net::UnixStream;

pub(in crate::tunnel::service) use crate::tunnel::service::unix::sys_files::bind;

/// The user and the process at the other end of the connection; none if the system cannot say.
pub(in crate::tunnel::service) fn peer(stream: &UnixStream) -> Option<(u32, u32)> {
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
