//! Windows: the filters, the record in the registry, the route memo, the process handle.

use crate::tunnel::service::session::Owner;
use crate::tunnel::win_route::{self, RouteMemo};

pub(super) fn remember() -> RouteMemo {
    win_route::remember()
}

/// Windows has no hold tunnel: nothing to stop.
pub(super) fn stop_held() -> anyhow::Result<()> {
    Ok(())
}

/// Nothing is held up again.
pub(super) fn rehold() {}

/// The route is not taken back by the service here.
pub(super) fn reclaim_default() -> bool {
    false
}

/// Nothing to check after the tunnel.
pub(super) fn ensure_default() {}

pub(super) fn restore(memo: RouteMemo, _failed: bool, _reclose: bool) {
    win_route::restore(memo);
}

/// The filters of the protection.
pub(super) use crate::tunnel::service::fence_watch as wall;

/// The record of the protection: the value `Hold` of the service's key in the registry.
pub(super) mod store {
    use crate::tunnel::service::hold::Hold;
    use crate::tunnel::service::registry::{delete_value, read_multi, write_multi};

    const VALUE: &str = "Hold";

    pub(crate) fn write(hold: Option<&Hold>) -> anyhow::Result<()> {
        match hold {
            Some(hold) => write_multi(VALUE, &[hold.encode()]),
            None => delete_value(VALUE),
        }
    }

    /// The record; one that cannot be read is erased and counts as none.
    pub(crate) fn read() -> Option<Hold> {
        let lines = read_multi(VALUE);
        let first = lines.first()?;
        let decoded = Hold::decode(first);
        if decoded.is_none() {
            tracing::warn!("the record of the protection cannot be read; erased");
            let _ = delete_value(VALUE);
        }
        decoded
    }
}

/// A process held by an open handle: the pid cannot be taken over while the handle lives.
pub(crate) struct Process(windows_sys::Win32::Foundation::HANDLE);

// SAFETY: a process handle is only queried and closed; it may be used from any thread.
unsafe impl Send for Process {}
unsafe impl Sync for Process {}

impl Process {
    pub(crate) fn open(pid: u32) -> Option<Self> {
        use windows_sys::Win32::System::Threading::{
            OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
        };
        let access = PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE;
        // SAFETY: the handle is checked here and closed in `drop`.
        let handle = unsafe { OpenProcess(access, 0, pid) };
        (!handle.is_null()).then_some(Self(handle))
    }
}

impl Owner for Process {
    fn alive(&self) -> bool {
        use windows_sys::Win32::Foundation::WAIT_TIMEOUT;
        use windows_sys::Win32::System::Threading::WaitForSingleObject;
        // SAFETY: the handle is ours and open; a zero wait only asks whether the process has ended.
        // (The exit code cannot tell: a process may end with the code that means "still active".)
        unsafe { WaitForSingleObject(self.0, 0) == WAIT_TIMEOUT }
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        // SAFETY: the handle is ours, opened in `open`, closed once.
        unsafe { windows_sys::Win32::Foundation::CloseHandle(self.0) };
    }
}
