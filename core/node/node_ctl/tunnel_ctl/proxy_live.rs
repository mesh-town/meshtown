//! The proxy changing under a running tunnel.

use super::ctl::TunnelCtl;
use super::links::{HelperLink, Rebind, Route};
use super::status::TunnelStatus;
use crate::tunnel::elevate::Elevate;

impl<E: Elevate + 'static, L: HelperLink, R: Rebind, N: Route> TunnelCtl<E, L, R, N> {
    /// The proxy was applied with `on` and `port`. A running tunnel is stopped at once when the proxy is off (with
    /// the reason in the status). The helper forwards to the port it was started with, so on another port it is
    /// stopped and started again, which hands it the new one; `reload` only looks for the interface again.
    pub(crate) async fn proxy_applied(&self, on: bool, port: u16) {
        let moved = self.set_socks(port);
        self.set_proxy(on);
        let running = matches!(self.status(), TunnelStatus::On { .. });
        match (running, on, moved) {
            (true, false, _) => self.proxy_off().await,
            (true, true, true) => self.restart_helper().await,
            _ => {}
        }
    }

    async fn restart_helper(&self) {
        self.disable().await;
        self.enable().await;
    }
}
