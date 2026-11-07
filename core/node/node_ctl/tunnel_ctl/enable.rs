//! Turning the tunnel on and off.

use std::time::Duration;

use super::ctl::TunnelCtl;
use super::links::{HelperLink, Rebind, Route, Session};
use super::status::TunnelStatus;
use crate::tunnel::elevate::{Elevate, LateRefusal};
use crate::tunnel::launch;

/// How long the helper has to answer `status` after the start (the password window is part of it).
const START_TIMEOUT: Duration = Duration::from_secs(60);
/// The pause between two questions while it starts.
const START_POLL: Duration = Duration::from_secs(1);

impl<E: Elevate, L: HelperLink, R: Rebind, N: Route> TunnelCtl<E, L, R, N> {
    /// Turns the tunnel on: the physical interface is found, the node's own sockets are bound to it, then the
    /// helper is started and waited for. Any failure leaves the sockets plain and the status `Error`.
    pub(crate) async fn enable(&self) {
        if !self.begin() {
            return;
        }
        match self.bring_up().await {
            Ok(iface) => self.set(TunnelStatus::On { iface }),
            Err(why) => self.fail(why).await,
        }
    }

    /// Only an off tunnel (or one that failed) starts; another start in progress is not doubled.
    fn begin(&self) -> bool {
        let mut inner = self.lock();
        let idle = matches!(inner.status, TunnelStatus::Off | TunnelStatus::Error(_));
        // A helper that may still be up (its session is kept) is stopped first, not doubled.
        let free = idle && inner.session.is_none();
        if free {
            inner.status = TunnelStatus::Starting;
        }
        free
    }

    async fn bring_up(&self) -> Result<String, String> {
        let phys = self
            .route
            .physical_iface()
            .await
            .map_err(|e| e.to_string())?;
        self.rebind.rebind(Some(&phys)).await;
        let launch = launch::prepare(&self.dir, self.socks, std::process::id())
            .map_err(|e| e.to_string())?;
        let mut late = self
            .elevate
            .spawn_helper(&launch.args)
            .map_err(|e| e.to_string())?;
        let session = Session {
            port: launch.control,
            token: launch.token,
        };
        self.lock().session = Some(session.clone());
        self.wait_running(&session, &mut late).await
    }

    /// The interface the helper reports once it runs; an early refusal or the timeout is the error.
    async fn wait_running(
        &self,
        session: &Session,
        late: &mut LateRefusal,
    ) -> Result<String, String> {
        let polling = tokio::time::timeout(START_TIMEOUT, self.poll_running(session));
        tokio::select! {
            refused = late.refused() => Err(refused.to_string()),
            done = polling => done.map_err(|_| "the helper did not start in time".to_string()),
        }
    }

    async fn poll_running(&self, session: &Session) -> String {
        loop {
            if let Ok(reply) = self.link.status(session).await {
                if reply.state == "running" {
                    return reply.iface;
                }
            }
            tokio::time::sleep(START_POLL).await;
        }
    }

    /// Turns the tunnel off: the helper is told to stop (it puts the routes and the DNS back), then the node's
    /// sockets are plain again. A tunnel that needs repair stays so; a stop that is not confirmed keeps the
    /// binding and the session (`Error`), so that the next `disable` or `tick` can try again.
    pub(crate) async fn disable(&self) {
        if self.status() == TunnelStatus::NeedsRepair {
            return;
        }
        let session = self.session();
        if let Some(session) = session {
            if !self.halt(&session).await {
                return self.hold("the stop was not confirmed".into());
            }
        }
        self.lock().session = None;
        self.rebind.rebind(None).await;
        self.set(TunnelStatus::Off);
    }
}
