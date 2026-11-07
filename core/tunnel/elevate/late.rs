//! A refusal that comes after `spawn_helper` has returned: on Linux a "no" in the polkit dialog given later than
//! the early window.

use tokio::sync::oneshot;

use super::command::ElevateError;

/// The receiver of at most one late error. Without a sender it never resolves.
pub(crate) struct LateRefusal(Option<oneshot::Receiver<ElevateError>>);

impl LateRefusal {
    /// Nothing can arrive (the systems that answer within `spawn_helper`).
    pub(crate) fn none() -> Self {
        Self(None)
    }

    /// A channel for the one late error and its receiver.
    pub(crate) fn channel() -> (oneshot::Sender<ElevateError>, Self) {
        let (tx, rx) = oneshot::channel();
        (tx, Self(Some(rx)))
    }

    /// Resolves with the late error; stays pending when there is none and never will be.
    pub(crate) async fn refused(&mut self) -> ElevateError {
        let Some(rx) = self.0.as_mut() else {
            return std::future::pending().await;
        };
        match rx.await {
            Ok(error) => error,
            Err(_) => std::future::pending().await,
        }
    }
}
