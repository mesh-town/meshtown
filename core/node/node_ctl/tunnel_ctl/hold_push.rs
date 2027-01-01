//! Telling the tunnel service about a new list or strictness: a running tunnel takes the list at once, and the
//! saved protection of an idle one takes it too, so neither keeps the old list until the next start.

use super::ctl::{refusal_reason, TunnelCtl};
use super::links::{HelperLink, Rebind, Route};
use super::status::TunnelStatus;
use crate::tunnel::elevate::Elevate;
use crate::tunnel::service::proto::NOT_OWNER;

/// How the channel starts the text of a refusal by the service.
const REFUSED: &str = "the helper refused: ";

impl<E: Elevate + 'static, L: HelperLink, R: Rebind, N: Route> TunnelCtl<E, L, R, N> {
    /// Whether a failure left a session behind: the helper may still be up, so the service is left alone.
    fn failed_with_session(&self) -> bool {
        let inner = self.lock();
        matches!(inner.status, TunnelStatus::Error(_)) && inner.session.is_some()
    }

    /// Sends the current list and strictness to the service, whether or not a tunnel runs: a running tunnel takes
    /// the list at once. A failure with a session is left alone. A refusal or silence is logged and the status
    /// stays as it is.
    pub(super) async fn push_hold(&self) {
        if self.failed_with_session() {
            return;
        }
        match self.link.hold(&self.apps(), self.strict()).await {
            Ok(_) => self.shared.set_hold_error(None),
            Err(e) => self.note_refusal(&e),
        }
    }

    /// A refusal is kept for the page; silence only goes to the log. A tunnel of another user is not an error:
    /// the list goes with the next start here.
    fn note_refusal(&self, e: &anyhow::Error) {
        if refusal_reason(e) == NOT_OWNER {
            tracing::info!(
                "the tunnel belongs to another user; the new list applies when the VPN starts here"
            );
            return self.shared.set_hold_error(None);
        }
        tracing::warn!("the tunnel service did not take the new list: {e:#}");
        if format!("{e:#}").starts_with(REFUSED) {
            self.shared.set_hold_error(Some(refusal_reason(e)));
        }
    }
}

#[cfg(test)]
#[path = "hold_push_tests.rs"]
mod tests;
