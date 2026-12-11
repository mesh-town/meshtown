//! A child process that waits for a password window: the window closes when the child ends, so a start that
//! is given up on kills the child. Linux (`pkexec`) and macOS (the window process) share this code.

#![cfg(unix)]
// Only Linux uses this code until the macOS window process exists.
#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

use std::process::Child;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

/// How often the child is looked at; the lock is free in between, so a kill gets in.
pub(super) const CHILD_POLL: Duration = Duration::from_millis(100);

/// Waits for the child to end; the exit code (`None` when a signal ended it).
pub(super) fn wait_child(child: &Mutex<Child>) -> std::io::Result<Option<i32>> {
    loop {
        let ended = child.lock().unwrap_or_else(|e| e.into_inner()).try_wait()?;
        if let Some(status) = ended {
            return Ok(status.code());
        }
        std::thread::sleep(CHILD_POLL);
    }
}

/// Ends the child; an error (`EPERM` once `pkexec` has become the root helper) means it could not be ended.
pub(super) fn kill_child(child: &Mutex<Child>) -> std::io::Result<()> {
    child.lock().unwrap_or_else(|e| e.into_inner()).kill()
}

/// The child that waits for the password window, if any. One slot per process.
pub(super) struct PromptSlot(Mutex<Option<Arc<Mutex<Child>>>>);

impl PromptSlot {
    pub(super) const fn new() -> Self {
        Self(Mutex::new(None))
    }

    fn guard(&self) -> MutexGuard<'_, Option<Arc<Mutex<Child>>>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Puts the child in the slot.
    pub(super) fn set(&self, child: &Arc<Mutex<Child>>) {
        *self.guard() = Some(child.clone());
    }

    /// Empties the slot, unless another run has put its own child there since.
    pub(super) fn clear(&self, child: &Arc<Mutex<Child>>) {
        let mut slot = self.guard();
        if slot.as_ref().is_some_and(|held| Arc::ptr_eq(held, child)) {
            *slot = None;
        }
    }

    /// Ends the child in the slot. `false`: none waits, or it could not be ended.
    pub(super) fn cancel(&self) -> bool {
        let child = self.guard().clone();
        child.is_some_and(|child| kill_child(&child).is_ok())
    }
}
