//! The parent watch: once a second the helper asks whether the node is still there; when it is gone, it stops.

use std::time::Duration;

use tokio_util::sync::CancellationToken;

/// How often the parent is asked about.
pub(crate) const PERIOD: Duration = Duration::from_secs(1);

/// Cancels `stop` when `alive(pid)` turns false; ends by itself when `stop` is cancelled for another reason.
pub(crate) async fn watch(
    pid: u32,
    stop: CancellationToken,
    period: Duration,
    alive: impl Fn(u32) -> bool,
) {
    let mut tick = tokio::time::interval(period);
    loop {
        tokio::select! {
            _ = stop.cancelled() => return,
            _ = tick.tick() => {}
        }
        if !alive(pid) {
            stop.cancel();
            return;
        }
    }
}

/// Whether the process exists (a process of another user counts: only its absence stops the helper).
#[cfg(unix)]
pub(crate) fn pid_alive(pid: u32) -> bool {
    let Ok(pid) = libc::pid_t::try_from(pid) else {
        return false;
    };
    // SAFETY: signal 0 only checks that the process exists.
    let rc = unsafe { libc::kill(pid, 0) };
    rc == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

#[cfg(windows)]
pub(crate) fn pid_alive(pid: u32) -> bool {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    const STILL_ACTIVE: u32 = 259;
    // SAFETY: the handle is checked and closed here; the exit code is written to a local.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return false;
        }
        let mut code = 0u32;
        let ok = GetExitCodeProcess(handle, &mut code);
        CloseHandle(handle);
        ok != 0 && code == STILL_ACTIVE
    }
}
