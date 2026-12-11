//! Lifting the protection of the apps: the release the service gets once the VPN is off for good.

use super::ctl::{refusal_reason, TunnelCtl};
use super::links::{HelperLink, Rebind, Route, Session};
use super::status::TunnelStatus;
use crate::tunnel::elevate::Elevate;

impl<E: Elevate + 'static, L: HelperLink, R: Rebind, N: Route> TunnelCtl<E, L, R, N> {
    /// The VPN is off for good (the wish says so) and the helper is gone: the service stops keeping the apps
    /// offline. A tunnel that only failed, while the wish is still "on", keeps the protection. A refusal is an
    /// `Error` that tells the user how to get out; `tick` sends the release again until the service accepts it.
    pub(super) async fn lift_protection(&self, session: Option<Session>) {
        if self.wished() {
            return;
        }
        if !self.link.installed().await {
            self.lock().unlifted = false;
            return;
        }
        let session = session.unwrap_or(Session {
            port: 0,
            token: String::new(),
        });
        match self.link.release(&session).await {
            Ok(_) => self.lock().unlifted = false,
            Err(e) => {
                let mut inner = self.lock();
                inner.unlifted = true;
                self.put(&mut inner, TunnelStatus::Error(format!(
                    "Apps in the virtual network stay offline: {}. To fix this, turn on the virtual network. Then turn it off. Or run \"meshtown tunnel-service release\".",
                    refusal_reason(&e)
                )));
            }
        }
    }

    pub(super) fn unlifted(&self) -> bool {
        self.lock().unlifted
    }

    /// The last release was refused and the VPN is still wished off: send it again; once it passes, the status is `Off`.
    pub(super) async fn retry_lift(&self) {
        self.lift_protection(None).await;
        if !self.unlifted() {
            self.set(TunnelStatus::Off);
        }
    }
}
