//! Keeping the tunnel: the periodic look at the helper, the check at the start and the repair.

use std::time::Duration;

use super::ctl::TunnelCtl;
use super::links::{HelperLink, Rebind, Route};
use super::status::TunnelStatus;
use crate::tunnel::elevate::{Elevate, ElevateError};
use crate::tunnel::{launch, parent, proc_start, state};

/// How long a repair may take (the password window is part of it).
const REPAIR_WAIT: Duration = Duration::from_secs(60);

/// How often the helper is asked while the tunnel is on.
#[allow(dead_code)] // used by the node's loop in the next step
pub(crate) const WATCH_PERIOD: Duration = Duration::from_secs(5);

impl<E: Elevate, L: HelperLink, R: Rebind, N: Route> TunnelCtl<E, L, R, N> {
    /// One look at a running tunnel (every `WATCH_PERIOD`): a helper that does not answer takes the node's
    /// sockets back to plain; a changed interface is looked up again by the helper and the sockets follow.
    pub(crate) async fn tick(&self) {
        match (self.status(), self.session()) {
            (TunnelStatus::On { iface }, Some(session)) => self.watch(&iface, &session).await,
            // A stop that was not confirmed is tried again.
            (TunnelStatus::Error(why), Some(_)) => self.fail(why).await,
            _ => {}
        }
    }

    async fn watch(&self, iface: &str, session: &super::links::Session) {
        match self.link.status(session).await {
            Ok(reply) if reply.state == "running" => {
                self.follow(iface, &reply.iface, session).await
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
            Ok(found) if !helper_is_alive(&found) => self.set(TunnelStatus::NeedsRepair),
            _ => self.set(TunnelStatus::Off),
        }
    }

    /// Starts `--restore` with administrator rights and waits for it: the status is `Off` once the state file is
    /// gone. A refused prompt (also a late one) or a restore that does not finish in time leaves `NeedsRepair`,
    /// so the user can try again.
    pub(crate) async fn repair(&self) -> Result<(), ElevateError> {
        if self.status() != TunnelStatus::NeedsRepair {
            let why = std::io::Error::other("nothing to repair");
            return Err(ElevateError::Os(why));
        }
        let args = launch::prepare_restore(&self.dir);
        let mut late = self.elevate.spawn_helper(&args)?;
        tokio::select! {
            biased;
            refused = late.refused() => Err(refused),
            done = self.wait_state_gone(REPAIR_WAIT) => self.repaired(done),
        }
    }

    fn repaired(&self, done: bool) -> Result<(), ElevateError> {
        if !done {
            let why = std::io::Error::other("the repair did not finish in time");
            return Err(ElevateError::Os(why));
        }
        self.set(TunnelStatus::Off);
        Ok(())
    }
}

/// Whether the helper that wrote `found` is still running: its pid is alive and began no later than the file.
fn helper_is_alive(found: &state::TunnelState) -> bool {
    parent::pid_alive(found.pid) && proc_start::is_ours(found.pid, found.started)
}
