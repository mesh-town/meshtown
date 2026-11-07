//! Keeping the tunnel: the periodic look at the helper, the check at the start and the repair.

use std::time::Duration;

use super::ctl::TunnelCtl;
use super::links::{HelperLink, Rebind, Route};
use super::status::TunnelStatus;
use crate::tunnel::elevate::{Elevate, ElevateError};
use crate::tunnel::{launch, parent, state};

/// How often the helper is asked while the tunnel is on.
#[allow(dead_code)] // used by the node's loop in the next step
pub(crate) const WATCH_PERIOD: Duration = Duration::from_secs(5);

impl<E: Elevate, L: HelperLink, R: Rebind, N: Route> TunnelCtl<E, L, R, N> {
    /// One look at a running tunnel (every `WATCH_PERIOD`): a helper that does not answer takes the node's
    /// sockets back to plain; a changed interface is looked up again by the helper and the sockets follow.
    pub(crate) async fn tick(&self) {
        let (TunnelStatus::On { iface }, Some(session)) = (self.status(), self.session()) else {
            return;
        };
        match self.link.status(&session).await {
            Ok(reply) if reply.state == "running" => {
                self.follow(&iface, &reply.iface, &session).await
            }
            _ => self.fail("the helper stopped answering".into()).await,
        }
    }

    async fn follow(&self, known: &str, seen: &str, session: &super::links::Session) {
        if known == seen {
            return;
        }
        let Ok(reply) = self.link.reload(session).await else {
            return self.fail("the helper stopped answering".into()).await;
        };
        self.rebind.rebind(Some(&reply.iface)).await;
        self.set(TunnelStatus::On { iface: reply.iface });
    }

    /// At the node's start: a state file of a helper that is gone means its changes were not undone.
    pub(crate) fn check_start(&self) {
        let file = launch::state_path(&self.dir);
        match state::read(&file) {
            Ok(found) if !parent::pid_alive(found.pid) => self.set(TunnelStatus::NeedsRepair),
            _ => self.set(TunnelStatus::Off),
        }
    }

    /// Starts `--restore` with administrator rights; the status is `Off` once it is started. A refused prompt
    /// leaves `NeedsRepair`, so the user can try again.
    pub(crate) fn repair(&self) -> Result<(), ElevateError> {
        let args = launch::prepare_restore(&self.dir);
        self.elevate.spawn_helper(&args)?;
        self.set(TunnelStatus::Off);
        Ok(())
    }
}
