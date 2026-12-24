//! Keeping the tunnel: the periodic look at the helper, the check at the start and the repair.

use std::time::Duration;

use super::ctl::TunnelCtl;
use super::links::{HelperLink, Rebind, Route, Session};
use super::status::TunnelStatus;
use crate::tunnel::elevate::{Elevate, ElevateError};
use crate::tunnel::{launch, parent, proc_start, state};

/// How long a repair may take (the password window is part of it).
const REPAIR_WAIT: Duration = Duration::from_secs(60);
/// Ticks in a row that a running helper may miss before the tunnel is called failed.
const MISS_LIMIT: u32 = 3;
/// Ticks in a row that a state file nobody can read may stay before the tunnel needs a repair.
const UNREADABLE_LIMIT: u32 = 3;

pub(super) const STOPPED: &str = "the system service stopped answering";
/// The reason when the checks stopped because the service was removed (or never was there): no protection is left.
pub(super) const NOT_INSTALLED: &str =
    "the system service is not installed. To install it, turn the virtual network off, then on.";

/// What one look at the helper found.
enum Look {
    /// The helper runs on this interface.
    Running(String),
    /// The service answered `off`: it was restarted and has no session.
    Restarted,
    /// No answer, or a state that is not `running` or `off`: the reason goes to the log.
    Silent(String),
}

/// How often the helper is asked while the tunnel is on.
pub(crate) const WATCH_PERIOD: Duration = Duration::from_secs(5);

impl<E: Elevate + 'static, L: HelperLink, R: Rebind, N: Route> TunnelCtl<E, L, R, N> {
    /// One look at the tunnel (every `WATCH_PERIOD`, one at a time with the transitions): a running helper is
    /// asked and told to look for the interface again; one that misses `MISS_LIMIT` ticks in a row takes the
    /// node's sockets back to plain; a changed interface is followed.
    pub(crate) async fn tick(&self) {
        self.reap().await;
        match (self.status(), self.session()) {
            (TunnelStatus::On { .. }, Some(_)) if !self.proxy_on() => self.proxy_off().await,
            (TunnelStatus::On { iface }, Some(session)) => self.watch(&iface, &session).await,
            // A stop that was not confirmed is tried again; for a VPN that is wished off it is the `off` itself,
            // so the outcome is `Off` and the protection is lifted.
            (TunnelStatus::Error(_), Some(_)) if !self.wished() => {
                self.disable().await;
                self.count_unreadable();
            }
            (TunnelStatus::Error(why), Some(_)) => {
                self.fail(why).await;
                self.count_unreadable();
            }
            (TunnelStatus::Error(_), None) if self.waits_for_route() => self.start_on_route().await,
            (TunnelStatus::Error(_), None) if self.wished() && self.lost() => {
                self.reconnect().await
            }
            (TunnelStatus::Error(_), None) if !self.wished() && self.unlifted() => {
                self.retry_lift().await
            }
            _ => {}
        }
    }

    /// The VPN is wished and the last start found no default route, or found it held by another tunnel.
    pub(super) fn waits_for_route(&self) -> bool {
        self.wished() && self.lock().no_route
    }

    /// A start that found no physical default route is made again as soon as there is one; the start is the usual one.
    async fn start_on_route(&self) {
        if self.route.physical_iface().await.is_ok() {
            self.enable().await;
        }
    }

    fn lost(&self) -> bool {
        self.lock().lost
    }

    /// The service was lost under a wished VPN: once it answers again the start is the usual one (it clears
    /// `lost`, so the start is made once per loss; a failed one is an ordinary `Error`).
    async fn reconnect(&self) {
        if self.link.answers().await {
            self.enable().await;
        }
    }

    /// The proxy was turned off under a running tunnel: stopped like `disable`, with the reason in the status.
    pub(super) async fn proxy_off(&self) {
        let off = super::ctl::PROXY_OFF;
        self.settle(off, TunnelStatus::Error(off.into())).await;
    }

    async fn watch(&self, iface: &str, session: &Session) {
        match self.look(session).await {
            Look::Running(seen) => self.follow(iface, seen, session).await,
            Look::Restarted => self.restarted().await,
            Look::Silent(why) => self.miss(&why).await,
        }
    }

    /// Asks `status`, then sends `reload` (every time). A service that answers `off` was restarted and has
    /// no session; any other miss (no answer, other state) is `Silent`.
    async fn look(&self, session: &Session) -> Look {
        let reply = match self.link.status(session).await {
            Ok(reply) => reply,
            Err(e) => return Look::Silent(format!("status: {e:#}")),
        };
        match reply.state.as_str() {
            "running" => self.reloaded(session).await,
            "off" => Look::Restarted,
            _ => Look::Silent(silent_state(&reply.state, &reply.reason)),
        }
    }

    async fn reloaded(&self, session: &Session) -> Look {
        match self.link.reload(session).await {
            Ok(reply) => Look::Running(reply.iface),
            Err(e) => Look::Silent(format!("reload: {e:#}")),
        }
    }

    async fn miss(&self, why: &str) {
        let (misses, missed) = {
            let mut inner = self.lock();
            inner.misses += 1;
            let missed = inner.misses >= MISS_LIMIT;
            inner.lost = inner.lost || missed;
            (inner.misses, missed)
        };
        tracing::warn!("the tunnel service missed a check ({misses} of {MISS_LIMIT}): {why}");
        if missed {
            let why = self.lost_reason().await;
            self.fail(why.into()).await;
        }
    }

    /// Why the checks stopped: a service that is gone from the machine keeps no protection, so it says so.
    async fn lost_reason(&self) -> &'static str {
        match self.link.installed().await {
            true => STOPPED,
            false => NOT_INSTALLED,
        }
    }

    /// The service answered with no session: the session is lost at once, and the usual start follows in the
    /// same tick (as after `MISS_LIMIT` misses, without the wait).
    async fn restarted(&self) {
        self.lock().lost = true;
        self.fail(STOPPED.into()).await;
        self.reconnect_if_wished().await;
    }

    async fn reconnect_if_wished(&self) {
        if !self.wished() {
            return;
        }
        self.reconnect().await;
    }

    async fn follow(&self, known: &str, seen: String, session: &Session) {
        self.lock().misses = 0;
        if known == seen {
            return;
        }
        match self.rebind_unless_off(Some(&seen)).await {
            Some(true) => {}
            // The wish was taken back: the `off` waiting in the queue stops the helper.
            None => return,
            Some(false) => {
                return self
                    .fail("Mesh Town did not restart on the new network adapter".into())
                    .await
            }
        }
        // The slots are up: the helper looks for the interface once more, now that the node's sockets follow.
        let _ = self.link.reload(session).await;
        self.set(TunnelStatus::On { iface: seen });
    }

    /// A state file that is there but cannot be read gives no word on the helper: after `UNREADABLE_LIMIT`
    /// ticks the tunnel needs a repair (the binding stays until the repair), instead of staying held for good.
    fn count_unreadable(&self) {
        let file = launch::state_path(&self.dir);
        let unreadable = file.exists() && state::read(&file).is_err();
        let mut inner = self.lock();
        inner.unreadable = if unreadable { inner.unreadable + 1 } else { 0 };
        let held = matches!(inner.status, TunnelStatus::Error(_));
        if held && inner.unreadable >= UNREADABLE_LIMIT {
            self.put(&mut inner, TunnelStatus::NeedsRepair);
        }
    }

    /// At the node's start: a state file of a helper that is gone means its changes were not undone.
    pub(crate) fn check_start(&self) {
        let file = launch::state_path(&self.dir);
        match state::read(&file) {
            Ok(found) if !helper_is_alive(&found) && !self.elevate.restores() => {
                let _ = std::fs::remove_file(&file);
                self.set(TunnelStatus::Off)
            }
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
        if !self.elevate.restores() {
            return self.clear_without_helper().await;
        }
        let args = launch::prepare_restore(&self.dir);
        let mut late = self.spawn(&args).await?;
        tokio::select! {
            biased;
            refused = late.refused() => Err(refused),
            done = self.wait_state_gone(REPAIR_WAIT) => self.repaired(done).await,
        }
    }

    /// An elevation that cannot restore has nothing to put back: the file of an earlier helper is dropped.
    async fn clear_without_helper(&self) -> Result<(), ElevateError> {
        let _ = std::fs::remove_file(launch::state_path(&self.dir));
        self.unbind(TunnelStatus::Off).await;
        Ok(())
    }

    async fn repaired(&self, done: bool) -> Result<(), ElevateError> {
        if !done {
            let why = std::io::Error::other("the repair did not finish in time");
            return Err(ElevateError::Os(why));
        }
        // The binding a held helper left (see `count_unreadable`) goes with the repair.
        self.unbind(TunnelStatus::Off).await;
        Ok(())
    }
}

/// Whether the helper that wrote `found` is still running: its pid is alive and began no later than the file.
fn helper_is_alive(found: &state::TunnelState) -> bool {
    parent::pid_alive(found.pid) && proc_start::is_ours(found.pid, found.started)
}

/// The reason for a state that is not `running` or `off`, with the reason of the service when it gives one.
fn silent_state(state: &str, reason: &str) -> String {
    match reason.is_empty() {
        true => format!("state {state}"),
        false => format!("state {state}: {reason}"),
    }
}

#[cfg(test)]
#[path = "upkeep_tests.rs"]
mod tests;
