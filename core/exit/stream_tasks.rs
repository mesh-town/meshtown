//! Tasks of one connection's exit streams: they end together with it.

use tokio::task::AbortHandle;

/// Abort handles of one connection's stream tasks; dropping the set aborts every task still running.
/// Declare it after the connection guard: a stream must not outlive its connection and hold its slot.
#[derive(Default)]
pub(super) struct StreamTasks(Vec<AbortHandle>);

impl StreamTasks {
    /// Remembers a task; the finished ones are forgotten first so the list doesn't grow with the stream count.
    pub(super) fn push(&mut self, handle: AbortHandle) {
        self.0.retain(|h| !h.is_finished());
        self.0.push(handle);
    }

    #[cfg(test)]
    pub(super) fn len(&self) -> usize {
        self.0.len()
    }
}

impl Drop for StreamTasks {
    fn drop(&mut self) {
        self.0.iter().for_each(AbortHandle::abort);
    }
}

#[cfg(test)]
#[path = "stream_tasks_tests.rs"]
mod tests;
