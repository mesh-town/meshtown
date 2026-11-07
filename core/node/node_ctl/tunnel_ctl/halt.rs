//! Stopping the helper and knowing that it is gone.

use std::time::Duration;

use super::ctl::TunnelCtl;
use super::links::{HelperLink, Rebind, Route, Session};
use crate::tunnel::elevate::Elevate;
use crate::tunnel::launch;

/// How long the helper has to take everything back after `stop` (it answers `stop` first and cleans up after).
const STOP_WAIT: Duration = Duration::from_secs(10);
const WATCH_STEP: Duration = Duration::from_millis(100);

impl<E: Elevate, L: HelperLink, R: Rebind, N: Route> TunnelCtl<E, L, R, N> {
    /// Whether the helper is certainly gone: it took `stop` and its state file (removed last) is gone, or it does
    /// not answer and has left no state file.
    pub(super) async fn halt(&self, session: &Session) -> bool {
        match self.link.stop(session).await {
            Ok(_) => self.wait_state_gone(STOP_WAIT).await,
            Err(_) => !self.state_file_exists(),
        }
    }

    pub(super) fn state_file_exists(&self) -> bool {
        launch::state_path(&self.dir).exists()
    }

    /// Waits until the state file is gone; `false` when it is still there after `limit`.
    pub(super) async fn wait_state_gone(&self, limit: Duration) -> bool {
        let gone = async {
            while self.state_file_exists() {
                tokio::time::sleep(WATCH_STEP).await;
            }
        };
        tokio::time::timeout(limit, gone).await.is_ok()
    }
}
