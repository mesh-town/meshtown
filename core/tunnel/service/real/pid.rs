//! A process known by its pid and start, for the platforms where there is no handle to hold.

use crate::tunnel::parent::pid_alive;
use crate::tunnel::proc_start::start_mark;
use crate::tunnel::service::session::Owner;

pub(crate) struct Process {
    pid: u32,
    /// The start mark at `open`; it tells the owner from a later process with the same pid.
    began: Option<u64>,
}

impl Process {
    pub(crate) fn open(pid: u32) -> Option<Self> {
        pid_alive(pid).then(|| Self {
            pid,
            began: start_mark(pid),
        })
    }
}

impl Owner for Process {
    fn alive(&self) -> bool {
        pid_alive(self.pid) && same_start(self.began, start_mark(self.pid))
    }
}

/// A failed read must not end a running tunnel: only two different marks prove another process.
fn same_start(began: Option<u64>, now: Option<u64>) -> bool {
    match (began, now) {
        (Some(began), Some(now)) => began == now,
        _ => true,
    }
}

#[cfg(test)]
#[path = "pid_tests.rs"]
mod tests;
