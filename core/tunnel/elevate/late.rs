//! A refusal that comes after `spawn_helper` has returned: on Linux a "no" in the polkit dialog given later than
//! the early window.

use tokio::sync::oneshot;

use super::command::ElevateError;

/// The receiver of at most one late error. Without a sender it never resolves.
pub(crate) struct LateRefusal {
    rx: Option<oneshot::Receiver<ElevateError>>,
    cancel: Option<Box<dyn Fn() -> bool + Send + Sync>>,
}

impl LateRefusal {
    /// Nothing can arrive (the systems that answer within `spawn_helper`).
    #[cfg(any(test, not(target_os = "linux")))]
    pub(crate) fn none() -> Self {
        Self {
            rx: None,
            cancel: None,
        }
    }

    #[cfg_attr(not(target_os = "linux"), allow(dead_code))] // the fake and Linux
    /// A channel for the one late error and its receiver.
    pub(crate) fn channel() -> (oneshot::Sender<ElevateError>, Self) {
        let (tx, rx) = oneshot::channel();
        let late = Self {
            rx: Some(rx),
            cancel: None,
        };
        (tx, late)
    }

    #[cfg_attr(not(target_os = "linux"), allow(dead_code))] // Linux and the fake
    /// The way to take the start back: what `cancel` calls (Linux: ends the `pkexec` whose window is still open).
    /// It answers whether the start was taken back for good.
    pub(crate) fn with_cancel(mut self, cancel: impl Fn() -> bool + Send + Sync + 'static) -> Self {
        self.cancel = Some(Box::new(cancel));
        self
    }

    #[cfg_attr(not(target_os = "linux"), allow(dead_code))] // Linux
    /// As `with_cancel`, except for a `direct` start (no password window, the helper runs from the first moment):
    /// there is nothing to take back, and a helper that runs is stopped the usual way, not killed.
    pub(crate) fn with_cancel_unless_direct(
        self,
        direct: bool,
        cancel: impl Fn() -> bool + Send + Sync + 'static,
    ) -> Self {
        match direct {
            true => self,
            false => self.with_cancel(cancel),
        }
    }

    /// Takes the start back. `true`: the password window is closed and nothing starts afterwards. `false`: there is
    /// nothing to take back with, or it is too late (the helper already runs as root and cannot be ended), so the
    /// helper may come up.
    pub(crate) fn cancel(&self) -> bool {
        let Some(cancel) = &self.cancel else {
            return false;
        };
        cancel()
    }

    /// Resolves with the late error; stays pending when there is none and never will be.
    pub(crate) async fn refused(&mut self) -> ElevateError {
        let Some(rx) = self.rx.as_mut() else {
            return std::future::pending().await;
        };
        match rx.await {
            Ok(error) => error,
            Err(_) => std::future::pending().await,
        }
    }
}
