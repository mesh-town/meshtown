//! What the controller needs from the outside.

use std::time::Duration;

use crate::transport::net_hyper::iface_hook::{set_out_iface, tunnel_iface};
use crate::tunnel::client::{ask, Cmd, Reply};
use crate::tunnel::guard::{physical_iface, GuardError};
use crate::web_gui::ActionError;

/// How to reach a started helper.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Session {
    pub(crate) port: u16,
    pub(crate) token: String,
}

/// The helper's control channel.
pub(crate) trait HelperLink {
    async fn status(&self, session: &Session) -> anyhow::Result<Reply>;
    async fn stop(&self, session: &Session) -> anyhow::Result<Reply>;
    async fn reload(&self, session: &Session) -> anyhow::Result<Reply>;
}

/// The node's own sockets: they leave through the physical interface (`Some`) or are plain again (`None`). The
/// real one sets the interface name and restarts the node's stack.
pub(crate) trait Rebind {
    /// `false`: the sockets could not be made to follow, so the tunnel must not be started over them.
    async fn rebind(&self, iface: Option<&str>) -> bool;

    /// How long after a rebinding the restarted slots may still be applying the proxy settings (a restart is
    /// only asked for, and applies them as it begins); the tunnel start waits for the proxy's word that long.
    fn proxy_settle(&self) -> Duration {
        Duration::ZERO
    }
}

/// One restart to ask for: a live slot's. `Busy` means "not now, ask again".
pub(crate) type Restarter = Box<dyn Fn() -> Result<(), ActionError> + Send + Sync>;

/// The restarts of every live slot of the node (each slot's transport sockets are created once).
pub(crate) trait Restart {
    fn restarters(&self) -> Vec<Restarter>;
}

/// The physical interface of the default route.
pub(crate) trait Route {
    async fn physical_iface(&self) -> Result<String, GuardError>;
}

/// The real channel.
pub(crate) struct ClientLink;

impl HelperLink for ClientLink {
    async fn status(&self, s: &Session) -> anyhow::Result<Reply> {
        ask(s.port, &s.token, Cmd::Status).await
    }

    async fn stop(&self, s: &Session) -> anyhow::Result<Reply> {
        ask(s.port, &s.token, Cmd::Stop).await
    }

    async fn reload(&self, s: &Session) -> anyhow::Result<Reply> {
        ask(s.port, &s.token, Cmd::Reload).await
    }
}

/// The real route lookup.
pub(crate) struct SystemRoute;

impl Route for SystemRoute {
    async fn physical_iface(&self) -> Result<String, GuardError> {
        physical_iface().await
    }
}

/// How often a restart that the node is not ready for is asked again, and for how long: a node that is still
/// starting takes it as soon as it is up.
pub(super) const RESTART_RETRY: Duration = Duration::from_millis(500);
pub(super) const RESTART_TRIES: u32 = 120;
/// How long a start waits for the proxy to be applied by the restarted slots.
const PROXY_SETTLE: Duration = Duration::from_secs(5);

/// The real rebinding: sets the interface the node's own sockets are bound to and restarts every slot, whose
/// transport sockets are created once and so only follow a restart. The same name again changes nothing. A slot
/// that stays busy for the whole wait is a failure.
pub(crate) struct NodeRebind<T>(pub(crate) T);

impl<T: Restart> Rebind for NodeRebind<T> {
    fn proxy_settle(&self) -> Duration {
        PROXY_SETTLE
    }

    async fn rebind(&self, iface: Option<&str>) -> bool {
        let now = tunnel_iface().current();
        if now.as_deref() == iface {
            return true;
        }
        set_out_iface(iface);
        let mut waiting = self.0.restarters();
        for _ in 0..RESTART_TRIES {
            // Restarted, or there is no network to restart (it joins with the new binding): done with it.
            waiting.retain(|restart| matches!(restart(), Err(ActionError::Busy(_))));
            if waiting.is_empty() {
                return true;
            }
            tokio::time::sleep(RESTART_RETRY).await;
        }
        false
    }
}
