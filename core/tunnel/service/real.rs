//! The service's own `Runner`: the physical interface, the route memo, the tunnel, the routes back.

use tokio_util::sync::CancellationToken;

use super::session::{Owner, Run, Runner, Up};
use crate::tunnel::{guard, run::tunnel_until, win_route};

/// The system: what the service uses outside tests.
pub(crate) struct SystemRunner;

impl Runner for SystemRunner {
    type Owner = Process;

    fn owner(&self, pid: u32) -> Option<Process> {
        Process::open(pid)
    }

    async fn run(&self, run: Run, stop: CancellationToken, up: Up) -> anyhow::Result<()> {
        let iface = guard::physical_iface().await?;
        let memo = win_route::remember();
        up.ready(iface);
        let outcome = tunnel_until(run.socks, run.apps, stop).await;
        win_route::restore(memo);
        outcome
    }

    async fn refresh(&self, previous: String) -> String {
        guard::refreshed_iface(&previous).await
    }
}

/// A process held by an open handle: the pid cannot be taken over while the handle lives.
#[cfg(windows)]
pub(crate) struct Process(windows_sys::Win32::Foundation::HANDLE);

// SAFETY: a process handle is only queried and closed; it may be used from any thread.
#[cfg(windows)]
unsafe impl Send for Process {}
#[cfg(windows)]
unsafe impl Sync for Process {}

#[cfg(windows)]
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

#[cfg(windows)]
impl Owner for Process {
    fn alive(&self) -> bool {
        use windows_sys::Win32::Foundation::WAIT_TIMEOUT;
        use windows_sys::Win32::System::Threading::WaitForSingleObject;
        // SAFETY: the handle is ours and open; a zero wait only asks whether the process has ended.
        // (The exit code cannot tell: a process may end with the code that means "still active".)
        unsafe { WaitForSingleObject(self.0, 0) == WAIT_TIMEOUT }
    }
}

#[cfg(windows)]
impl Drop for Process {
    fn drop(&mut self) {
        // SAFETY: the handle is ours, opened in `open`, closed once.
        unsafe { windows_sys::Win32::Foundation::CloseHandle(self.0) };
    }
}

/// Off Windows the service does not run; the type keeps the code whole.
#[cfg(not(windows))]
pub(crate) struct Process(u32);

#[cfg(not(windows))]
impl Process {
    pub(crate) fn open(pid: u32) -> Option<Self> {
        crate::tunnel::parent::pid_alive(pid).then_some(Self(pid))
    }
}

#[cfg(not(windows))]
impl Owner for Process {
    fn alive(&self) -> bool {
        crate::tunnel::parent::pid_alive(self.0)
    }
}
