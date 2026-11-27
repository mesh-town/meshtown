//! The `libproc` calls: process ids, descriptors, socket details and the executable's path. The only `unsafe` of
//! the macOS owner lookup.

use std::ffi::c_void;

/// `PROC_PIDFDSOCKETINFO` of `proc_pidfdinfo`.
const PROC_PIDFDSOCKETINFO: libc::c_int = 3;

/// Room for a `socket_fdinfo` (about 800 bytes) with some to spare, in words so reads are aligned.
pub(super) const INFO_WORDS: usize = 160;

/// The ids of all processes the caller may see.
pub(super) fn pids() -> Vec<i32> {
    // SAFETY: a null buffer asks for the size; the second call gets a buffer of the size it is told.
    unsafe {
        // The wrapper returns the number of ids, not bytes; the table may grow between the two calls.
        let count = libc::proc_listallpids(std::ptr::null_mut(), 0);
        if count <= 0 {
            return Vec::new();
        }
        let mut ids = vec![0i32; count as usize + 32];
        let size = (ids.len() * 4) as libc::c_int;
        let got = libc::proc_listallpids(ids.as_mut_ptr().cast::<c_void>(), size);
        ids.truncate(got.max(0) as usize);
        ids.retain(|pid| *pid > 0);
        ids
    }
}

/// The descriptors of a process that are sockets; empty if the process is gone or not ours to look at.
pub(super) fn socket_fds(pid: i32) -> Vec<i32> {
    // SAFETY: the buffer is as long as the size passed; the system fills whole `proc_fdinfo` entries.
    unsafe {
        let bytes = libc::proc_pidinfo(pid, libc::PROC_PIDLISTFDS, 0, std::ptr::null_mut(), 0);
        if bytes <= 0 {
            return Vec::new();
        }
        let room = bytes as usize / std::mem::size_of::<libc::proc_fdinfo>() + 16;
        let mut fds = vec![
            libc::proc_fdinfo {
                proc_fd: 0,
                proc_fdtype: 0
            };
            room
        ];
        let size = (room * std::mem::size_of::<libc::proc_fdinfo>()) as libc::c_int;
        let got = libc::proc_pidinfo(pid, libc::PROC_PIDLISTFDS, 0, fds.as_mut_ptr().cast(), size);
        fds.truncate(got.max(0) as usize / std::mem::size_of::<libc::proc_fdinfo>());
        let socket = libc::PROX_FDTYPE_SOCKET as u32;
        fds.iter()
            .filter(|f| f.proc_fdtype == socket)
            .map(|f| f.proc_fd)
            .collect()
    }
}

/// The raw `socket_fdinfo` of a descriptor, with the number of valid bytes; `None` if the call fails.
pub(super) fn socket_info(pid: i32, fd: i32) -> Option<([u64; INFO_WORDS], usize)> {
    let mut buf = [0u64; INFO_WORDS];
    let size = std::mem::size_of_val(&buf) as libc::c_int;
    // SAFETY: the buffer is as long as the size passed.
    let got = unsafe {
        libc::proc_pidfdinfo(pid, fd, PROC_PIDFDSOCKETINFO, buf.as_mut_ptr().cast(), size)
    };
    (got > 0).then_some((buf, got as usize))
}

/// The full path of the process's executable; `None` if the process is gone or not ours to look at.
pub(super) fn path_of(pid: i32) -> Option<String> {
    let mut buf = vec![0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
    // SAFETY: the buffer is as long as the size passed.
    let got = unsafe { libc::proc_pidpath(pid, buf.as_mut_ptr().cast(), buf.len() as u32) };
    (got > 0).then(|| String::from_utf8_lossy(&buf[..got as usize]).into_owned())
}
