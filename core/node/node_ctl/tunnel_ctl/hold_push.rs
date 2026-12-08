//! Telling the tunnel service about a new list or strictness while no tunnel of the node runs: the service takes
//! the list only with a start, so without this the saved protection would keep the old one until the next start.

use super::ctl::{refusal_reason, TunnelCtl};
use super::links::{HelperLink, Rebind, Route};
use super::status::TunnelStatus;
use crate::tunnel::elevate::Elevate;

/// How the channel starts the text of a refusal by the service.
const REFUSED: &str = "the helper refused: ";

impl<E: Elevate + 'static, L: HelperLink, R: Rebind, N: Route> TunnelCtl<E, L, R, N> {
    /// Whether no tunnel of the node is up or on its way: `Off` or a failure that left no session behind.
    fn tunnel_is_idle(&self) -> bool {
        let inner = self.lock();
        let idle = matches!(inner.status, TunnelStatus::Off | TunnelStatus::Error(_));
        idle && inner.session.is_none()
    }

    /// Sends the current list and strictness to the service when no tunnel runs; a running one keeps its list
    /// until the next start. A refusal or silence is logged and the status stays as it is.
    pub(super) async fn push_hold(&self) {
        if !self.tunnel_is_idle() {
            return;
        }
        match self.link.hold(&self.apps(), self.strict()).await {
            Ok(_) => self.shared.set_hold_error(None),
            Err(e) => self.note_refusal(&e),
        }
    }

    /// A refusal is kept for the page; silence only goes to the log.
    fn note_refusal(&self, e: &anyhow::Error) {
        tracing::warn!("the tunnel service did not take the new list: {e:#}");
        if format!("{e:#}").starts_with(REFUSED) {
            self.shared.set_hold_error(Some(refusal_reason(e)));
        }
    }
}

#[cfg(test)]
#[path = "hold_push_tests.rs"]
mod tests;
