//! What the controller needs from the outside.

use std::sync::Arc;
use std::time::Duration;

use crate::node::node_ctl::NodeCtl;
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
    async fn rebind(&self, iface: Option<&str>);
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
const RESTART_RETRY: Duration = Duration::from_millis(500);
const RESTART_TRIES: u32 = 120;

/// The real rebinding: sets the interface the node's own sockets are bound to and restarts the main slot, whose
/// transport sockets are created once and so only follow a restart. The same name again changes nothing.
pub(crate) struct NodeRebind(pub(crate) Arc<NodeCtl>);

impl Rebind for NodeRebind {
    async fn rebind(&self, iface: Option<&str>) {
        let now = tunnel_iface().current();
        if now.as_deref() == iface {
            return;
        }
        set_out_iface(iface);
        for _ in 0..RESTART_TRIES {
            match self.0.request_restart() {
                Err(ActionError::Busy(_)) => tokio::time::sleep(RESTART_RETRY).await,
                // Restarted, or there is no network to restart (it joins with the new binding).
                _ => return,
            }
        }
    }
}
