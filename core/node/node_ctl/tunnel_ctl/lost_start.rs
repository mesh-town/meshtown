//! A start that the service lost: it restarted after it took the start and now answers `off`.

use super::ctl::TunnelCtl;
use super::links::{HelperLink, Rebind, Route};
use super::upkeep::STOPPED;
use crate::tunnel::elevate::Elevate;

/// Starts in a row that the service may lose and that `tick` still makes again.
pub(super) const RESTART_LIMIT: u32 = 3;

impl<E: Elevate + 'static, L: HelperLink, R: Rebind, N: Route> TunnelCtl<E, L, R, N> {
    /// The service took the start and then answered `off`: it has no session of ours. The wait ends with the error
    /// of a lost service, and `tick` starts again (`lost`) up to `RESTART_LIMIT` times in a row, so that a service
    /// that falls at every start does not make an endless circle.
    pub(super) fn lost_in_start(&self) -> String {
        let mut inner = self.lock();
        inner.restarts += 1;
        inner.lost = inner.restarts <= RESTART_LIMIT;
        STOPPED.to_string()
    }

    /// A new wish of the user starts the count again.
    pub(super) fn clear_restarts(&self) {
        self.lock().restarts = 0;
    }
}
