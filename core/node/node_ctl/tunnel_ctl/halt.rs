//! Stopping the helper and knowing that it is gone.

use std::time::Duration;

use super::ctl::TunnelCtl;
use super::links::{HelperLink, Rebind, Route, Session};
use crate::tunnel::elevate::Elevate;
use crate::tunnel::{launch, parent, state};

/// How long the helper has to take everything back after `stop` (it answers `stop` first and cleans up after).
const STOP_WAIT: Duration = Duration::from_secs(10);
const WATCH_STEP: Duration = Duration::from_millis(100);

/// The outcome of stopping the helper.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Halt {
    Gone,
    Held,
    Crashed,
}

impl<E: Elevate + 'static, L: HelperLink, R: Rebind, N: Route> TunnelCtl<E, L, R, N> {
    /// What became of the helper after `stop`: it took the stop and its state file (removed last) is gone, or it
    /// does not answer and has left no state file (`Gone`); it is dead but left the state file, the kernel has
    /// closed its device, the DNS is not put back (`Crashed`); it may still be up (`Held`).
    pub(super) async fn halt(&self, session: &Session) -> Halt {
        match self.link.stop(session).await {
            Ok(_) if self.wait_state_gone(STOP_WAIT).await => Halt::Gone,
            _ => self.after_silence(),
        }
    }

    fn after_silence(&self) -> Halt {
        let file = launch::state_path(&self.dir);
        match (file.exists(), state::read(&file)) {
            (false, _) => Halt::Gone,
            (true, Ok(found)) if !parent::pid_alive(found.pid) => Halt::Crashed,
            _ => Halt::Held,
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
