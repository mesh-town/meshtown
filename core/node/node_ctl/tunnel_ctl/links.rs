//! What the controller needs from the outside.

use crate::tunnel::client::{ask, Cmd, Reply};
use crate::tunnel::guard::{physical_iface, GuardError};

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
#[allow(dead_code)] // wired in by the node in the next step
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
#[allow(dead_code)] // wired in by the node in the next step
pub(crate) struct SystemRoute;

impl Route for SystemRoute {
    async fn physical_iface(&self) -> Result<String, GuardError> {
        physical_iface().await
    }
}
