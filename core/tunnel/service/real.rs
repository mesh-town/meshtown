//! The service's own `Runner`: the physical interface, the route memo, the tunnel, the routes back.

use tokio_util::sync::CancellationToken;

use super::hold::Hold;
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

    fn hold(&self, hold: Option<&Hold>) -> anyhow::Result<()> {
        let Some(hold) = hold else {
            return wall::lift(|| store::write(None));
        };
        wall::arm(hold, Box::new(|record| store::write(Some(record))))?;
        store::write(Some(hold))
    }

    fn saved_hold(&self) -> Option<Hold> {
        store::read()
    }
}

/// The filters of the protection.
#[cfg(windows)]
use super::fence_watch as wall;

/// Off Windows there are no filters; the record alone is written.
#[cfg(not(windows))]
mod wall {
    use super::Hold;
    use crate::tunnel::service::fence::Record;

    pub(super) fn arm(_hold: &Hold, _record: Record) -> anyhow::Result<()> {
        Ok(())
    }

    pub(super) fn lift(erase: impl FnOnce() -> anyhow::Result<()>) -> anyhow::Result<()> {
        erase()
    }
}

/// The record of the protection: the value `Hold` of the service's key in the registry.
#[cfg(windows)]
mod store {
    use super::Hold;
    use crate::tunnel::service::registry::{delete_value, read_multi, write_multi};

    const VALUE: &str = "Hold";

    pub(super) fn write(hold: Option<&Hold>) -> anyhow::Result<()> {
        match hold {
            Some(hold) => write_multi(VALUE, &[hold.encode()]),
            None => delete_value(VALUE),
        }
    }

    /// The record; one that cannot be read is erased and counts as none.
    pub(super) fn read() -> Option<Hold> {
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

/// Off Windows the service does not run: there is no record.
#[cfg(not(windows))]
mod store {
    use super::Hold;

    pub(super) fn write(_hold: Option<&Hold>) -> anyhow::Result<()> {
        anyhow::bail!("the tunnel service runs on Windows only")
    }

    pub(super) fn read() -> Option<Hold> {
        None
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
