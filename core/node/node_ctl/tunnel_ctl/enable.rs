//! Turning the tunnel on and off.

use std::time::Duration;

use super::ctl::joined;
use super::ctl::TunnelCtl;
use super::links::{HelperLink, Rebind, Route, Session};
use super::notes::{joined_note, OTHER_TUNNEL_NOTE, WAITING_NOTE};
use super::orphan::Orphan;
use super::start_timing::Phases;
use super::status::TunnelStatus;
use crate::node::output::say;
use crate::tunnel::elevate::{Elevate, ElevateError, LateRefusal};
use crate::tunnel::guard::GuardError;
use crate::tunnel::{launch, HelperArgs};

/// How long the helper has to answer `status` after the start (the password window is part of it).
const START_TIMEOUT: Duration = Duration::from_secs(60);
const NOT_IN_TIME: &str = "the system service did not start in time";
const WITHDRAWN: &str = "the wish was taken back";
/// The wish was taken back and the start was cancelled for good: no helper will come up from it.
const TAKEN_BACK: &str = "the start was taken back";
const REBIND_FAILED: &str = "Mesh Town did not restart on your network adapter";
/// A spare wait after the slots are up for a proxy word that has not come yet. The node applies the process's
/// proxy settings (a pending port included) before it attaches, so the word normally arrives before `Up`.
const PROXY_AFTER_UP: Duration = Duration::from_secs(1);
/// The pause between two questions while it starts.
const START_POLL: Duration = Duration::from_secs(1);

/// Whether the start failed because the person refused the password window.
fn is_refusal(why: &str) -> bool {
    why.starts_with(&ElevateError::Refused.to_string())
}

impl<E: Elevate + 'static, L: HelperLink, R: Rebind, N: Route> TunnelCtl<E, L, R, N> {
    /// Turns the tunnel on: the physical interface is found, the node's own sockets are bound to it, then the
    /// helper is started and waited for. Any failure leaves the sockets plain and the status `Error`.
    pub(crate) async fn enable(&self) {
        if !self.begin() {
            return;
        }
        if !self.proxy_on() {
            return self.set(TunnelStatus::Error(super::ctl::PROXY_OFF.into()));
        }
        let mut phases = Phases::new();
        let drained = self.drain_orphan().await;
        phases.mark("orphan");
        if !drained {
            return self.withdraw(true).await;
        }
        // The helper of the start taken back before did not come up well (`NeedsRepair`): no new window over it.
        if self.status() != TunnelStatus::Starting {
            return;
        }
        match self.bring_up(&mut phases).await {
            Ok(iface) => {
                self.finish_start(iface);
                // A change made while the helper started has not reached it yet.
                self.push_hold().await;
            }
            Err(why) if why == WITHDRAWN => self.withdraw(true).await,
            Err(why) if why == TAKEN_BACK => self.withdraw(false).await,
            Err(why) if is_refusal(&why) => self.refuse(why).await,
            Err(why) => self.fail(why).await,
        }
    }

    /// The password window was refused: the start fails as usual, then the wish is dropped.
    async fn refuse(&self, why: String) {
        self.fail(why).await;
        self.forget_wish();
    }

    /// The password window was refused: the wish "on" is dropped from the settings file, so that the window does
    /// not open again at the next start of the node. A new wish "on" that waits in the queue is kept. The
    /// status stays the error of the refusal.
    fn forget_wish(&self) {
        if self.shared.start_waits() {
            return;
        }
        let saved = self.saved.lock().unwrap_or_else(|e| e.into_inner()).clone();
        match saved.save_off() {
            Ok(()) => self.shared.set_desired(false),
            Err(e) => say("tunnel", format!("could not save the refusal: {e}")),
        }
    }

    /// Only an off tunnel (or one that failed) starts; another start in progress is not doubled.
    fn begin(&self) -> bool {
        let mut inner = self.lock();
        let idle = matches!(inner.status, TunnelStatus::Off | TunnelStatus::Error(_));
        // A helper that may still be up (its session is kept) is stopped first, not doubled.
        let free = idle && inner.session.is_none();
        if free {
            inner.misses = 0;
            inner.unreadable = 0;
            inner.no_route = false;
            inner.lost = false;
            inner.unlifted = false;
            self.shared.set_hold_error(None);
            self.put(&mut inner, TunnelStatus::Starting);
        }
        free
    }

    /// The start succeeded: `On` only while the status is still the `Starting` of this very start.
    fn finish_start(&self, iface: String) {
        let mut inner = self.lock();
        if inner.status == TunnelStatus::Starting {
            inner.restarts = 0;
            self.put(&mut inner, TunnelStatus::On { iface });
        }
    }

    /// The wish was taken back while the start waited: the window is closed already, the sockets are plain again
    /// and the tunnel is simply off (a helper that got up meanwhile is stopped the usual way).
    /// A taken-back start that is still looked at (an orphan, which has its own session) is reaped while the
    /// sockets are made plain, whether or not the helper has written its state file yet. Only a helper whose
    /// session is known (no orphan, state file there) is stopped through `settle`.
    /// `may_come`: the start could not be cancelled, so a helper may still come up and is watched for.
    async fn withdraw(&self, may_come: bool) {
        // A helper that starts after this reads no token and does nothing.
        launch::remove_token(&self.dir);
        if self.has_orphan() {
            return self.unbind_reaping(TunnelStatus::Off).await;
        }
        if self.state_file_exists() {
            return self
                .settle(
                    "the system service did not confirm the stop",
                    TunnelStatus::Off,
                )
                .await;
        }
        if may_come {
            self.watch_late_helper();
        }
        self.unbind_reaping(TunnelStatus::Off).await
    }

    /// Why the route lookup failed. A missing default route, or one held by another tunnel, is waited for
    /// (see `tick`): the start is made again once the route is physical.
    fn route_refused(&self, e: GuardError) -> String {
        self.lock().no_route = true;
        let note = match e {
            GuardError::NoRoute => WAITING_NOTE,
            GuardError::OtherTunnel(_) => OTHER_TUNNEL_NOTE,
        };
        joined_note(&e.to_string(), note)
    }

    async fn bring_up(&self, phases: &mut Phases) -> Result<String, String> {
        let phys = self
            .route
            .physical_iface()
            .await
            .map_err(|e| self.route_refused(e))?;
        phases.mark("route");
        let seen = self.shared.tells();
        let rebound = self.rebind_unless_off(Some(&phys)).await;
        phases.mark("restart");
        match rebound {
            Some(true) => {}
            Some(false) => return Err(REBIND_FAILED.into()),
            None => return Err(WITHDRAWN.into()),
        }
        self.take_proxy_told(seen).await?;
        phases.mark("proxy");
        if !self.wished() {
            return Err(WITHDRAWN.into());
        }
        let launch = launch::prepare(
            &self.dir,
            self.socks(),
            std::process::id(),
            &self.apps(),
            self.strict(),
        )
        .map_err(|e| e.to_string())?;
        phases.mark("prepare");
        let session = Session {
            port: launch.control,
            token: launch.token,
        };
        let mut late = self.spawned(&launch.args, &session).await?;
        phases.mark("helper");
        self.lock().session = Some(session.clone());
        let running = self.wait_running(&session, &mut late).await;
        phases.mark("running");
        running
    }

    /// The helper's start, waited for until the wish is taken back: then the start is left to finish in `orphan`.
    async fn spawned(&self, args: &HelperArgs, session: &Session) -> Result<LateRefusal, String> {
        let mut task = self.spawn_task(args);
        let done = tokio::select! {
            done = &mut task => done,
            _ = self.shared.wish_off() => {
                // The password window is closed; the start then ends with a refusal in `orphan`.
                self.elevate.cancel_prompt();
                self.lock().orphan = Some(Orphan::pending(task, session.clone()));
                return Err(WITHDRAWN.into());
            }
        };
        joined(done).map_err(|e| e.to_string())
    }

    /// The rebinding, which returns once every slot is up; `None` when the wish was taken back meanwhile (the
    /// wait is dropped, the restarts already asked for go on by themselves).
    pub(super) async fn rebind_unless_off(&self, iface: Option<&str>) -> Option<bool> {
        tokio::select! {
            biased;
            done = self.rebind.rebind(iface) => Some(done),
            _ = self.shared.wish_off() => None,
        }
    }

    /// The slots applied the proxy settings (a pending port included) and the proxy told so: the helper gets the
    /// port the proxy listens on now, not the one before the restart. Most words came before the slot was `Up`;
    /// a late one is waited for briefly.
    async fn take_proxy_told(&self, seen: u64) -> Result<(), String> {
        if self.shared.tells() <= seen && !self.shared.told_after(seen, PROXY_AFTER_UP).await {
            return Ok(());
        }
        let (on, port) = self.shared.proxy().unwrap_or((true, self.socks()));
        self.set_socks(port);
        self.set_proxy(on);
        match on {
            true => Ok(()),
            false => Err(super::ctl::PROXY_OFF.into()),
        }
    }

    /// The interface the helper reports once it runs; an early refusal or the timeout is the error.
    async fn wait_running(
        &self,
        session: &Session,
        late: &mut LateRefusal,
    ) -> Result<String, String> {
        let polling = tokio::time::timeout(START_TIMEOUT, self.poll_running(session));
        let result = tokio::select! {
            refused = late.refused() => Err(refused.to_string()),
            done = polling => done.unwrap_or_else(|_| Err(NOT_IN_TIME.to_string())),
            _ = self.shared.wish_off() => Err(WITHDRAWN.to_string()),
        };
        // A password window still open must not start the helper later, with nobody waiting for it.
        match &result {
            Err(why) if why == WITHDRAWN => match late.cancel() {
                true => Err(TAKEN_BACK.to_string()),
                false => result,
            },
            Err(why) if why == NOT_IN_TIME => {
                late.cancel();
                result
            }
            _ => result,
        }
    }

    /// The helper's own word on a failed start. A missing default route is told the same way as when the node
    /// finds it itself: the start is made again once there is a route (see `tick`); other reasons are final.
    fn helper_refused(&self, reason: &str) -> String {
        let said = format!("the system service could not start: {reason}");
        if reason != GuardError::NoRoute.to_string() {
            return said;
        }
        self.lock().no_route = true;
        joined_note(&said, WAITING_NOTE)
    }

    /// The interface once the helper runs; the helper's own word on a failed start ends the wait at once.
    async fn poll_running(&self, session: &Session) -> Result<String, String> {
        loop {
            if let Some(why) = launch::read_start_error(&self.dir) {
                return Err(format!("the system service could not start: {why}"));
            }
            if let Ok(reply) = self.link.status(session).await {
                if reply.state == "running" {
                    return Ok(reply.iface);
                }
                if reply.state == "off" {
                    return Err(self.lost_in_start());
                }
                if reply.state == "failed" {
                    return Err(self.helper_refused(&reply.reason));
                }
            }
            tokio::time::sleep(START_POLL).await;
        }
    }

    /// Turns the tunnel off: the helper is told to stop (it puts the routes and the DNS back), then the node's
    /// sockets are plain again. A tunnel that needs repair stays so; a stop that is not confirmed keeps the
    /// binding and the session (`Error`), so that the next `disable` or `tick` can try again.
    pub(crate) async fn disable(&self) {
        {
            let mut inner = self.lock();
            inner.no_route = false;
            inner.lost = false;
        }
        if self.status() == TunnelStatus::NeedsRepair {
            return;
        }
        self.settle(
            "the system service did not confirm the stop",
            TunnelStatus::Off,
        )
        .await;
    }
}
