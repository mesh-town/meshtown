//! How the session decides about the protection: arming it from the record at the start of the service, when a
//! tunnel is started, and lifting it by `release`. A part of `session`, apart to keep it short.

use std::time::{Duration, Instant};

use super::{Active, Run, Runner, Sessions, SessionsShared, SessionsState};
use crate::tunnel::apps::{self, AppList};
use crate::tunnel::service::caller::Caller;
use crate::tunnel::service::hold::Hold;
use crate::tunnel::service::proto::{self, NOT_OWNER};
use crate::tunnel::service::session::Owner;

/// How seldom the log repeats that the protection cannot be armed.
const WARN_EVERY: Duration = Duration::from_secs(60);

impl<R: Runner> Sessions<R> {
    /// Arms the protection from the record left by the last run, if there is one; when the system is not ready
    /// for it yet, tries again every period until it is, or until a start or a release decides otherwise.
    pub(crate) fn resume(&self) {
        let Some(saved) = self.shared.runner.saved_hold() else {
            return;
        };
        let decided = self.shared.lock().decided;
        if self.shared.runner.hold(Some(&saved)).is_ok() {
            return;
        }
        let shared = self.shared.clone();
        crate::node::output::spawn(async move { shared.rearm(saved, decided).await });
    }
}

impl<R: Runner> SessionsShared<R> {
    /// The retries of `resume`: the first failure is logged, then at most one in `WARN_EVERY`.
    pub(super) async fn rearm(&self, hold: Hold, decided: u64) {
        let mut warned: Option<Instant> = None;
        loop {
            tokio::time::sleep(self.period).await;
            let inner = self.lock();
            if inner.closed || inner.decided != decided {
                return;
            }
            let Err(why) = self.runner.hold(Some(&hold)) else {
                return;
            };
            if warned.is_none_or(|at| at.elapsed() >= WARN_EVERY) {
                tracing::warn!("cannot arm the protection of the VPN apps: {why:#}");
                warned = Some(Instant::now());
            }
        }
    }

    /// `release`: lifts the protection and leaves the tunnel alone. Without a tunnel, or with one whose owner is
    /// dead, anyone may; otherwise only the owner.
    pub(super) fn release(&self, pid: u32) -> String {
        let mut inner = self.lock();
        let stranger = inner
            .active
            .as_ref()
            .is_some_and(|a| a.owner.alive() && a.caller.pid != pid);
        if stranger {
            return proto::error_line(NOT_OWNER);
        }
        match self.runner.hold(None) {
            Ok(()) => {
                inner.decided += 1;
                drop(inner);
                self.status()
            }
            Err(why) => proto::error_line(&format!(
                "cannot lift the protection of the VPN apps: {why:#}"
            )),
        }
    }

    /// The protection for a start with `run`, decided before the tunnel comes up: armed with the record of the
    /// run, or lifted. The error answer when the system refuses; the decision counts only when it went through.
    pub(super) fn decide(
        &self,
        inner: &mut SessionsState<R::Owner>,
        run: &Run,
    ) -> Result<(), String> {
        let done = if run.hold {
            self.arm_for(run)
        } else {
            self.runner
                .hold(None)
                .map_err(|why| format!("cannot lift the protection of the VPN apps: {why:#}"))
        };
        if done.is_ok() {
            inner.decided += 1;
        }
        done
    }

    fn arm_for(&self, run: &Run) -> Result<(), String> {
        let record = Hold::for_start(&apps::snapshot(&run.apps), self.runner.saved_hold());
        let armed = self.runner.hold(Some(&record));
        armed.map_err(|why| format!("cannot keep the VPN apps offline: {why:#}"))
    }

    /// `hold`: the list or the strictness changed. While the owner of a tunnel is alive, only a caller that may
    /// change its list is heard. A tunnel that is on takes the new list for its next sessions and the record
    /// follows (see `update_live`). Without a tunnel the record follows: lifted for `hold == false`, otherwise
    /// renewed with the new list, and only when a record is there (the command updates the protection, it does
    /// not turn it on).
    pub(super) fn update_hold(&self, caller: &Caller, apps: &AppList, hold: bool) -> String {
        let mut inner = self.lock();
        if let Some(active) = &inner.active {
            if is_barred(caller, active) {
                return proto::error_line(NOT_OWNER);
            }
            let live = active.apps.clone();
            drop(inner);
            return self.update_live(&live, apps, hold);
        }
        let done = self.renew(apps, hold);
        if matches!(done, Ok(true)) {
            inner.decided += 1;
        }
        drop(inner);
        match done {
            Ok(_) => self.status(),
            Err(why) => proto::error_line(&why),
        }
    }

    /// The tunnel is on: the record is written first, then the list changes (also when the write fails). The
    /// record follows an old one; without one it is new only for `hold == true`. Where the protection stands
    /// beside the tunnel, the record is taken by it at once.
    fn update_live(&self, live: &apps::LiveList, new: &AppList, hold: bool) -> String {
        let saved = self.runner.saved_hold();
        let record = match (saved, hold) {
            (Some(saved), _) => Some(Hold::for_start(new, Some(saved))),
            (None, true) => Some(Hold::for_start(new, None)),
            (None, false) => None,
        };
        let done = record.map_or(Ok(()), |record| self.runner.save_hold(&record));
        apps::replace(live, new.clone());
        match done {
            Ok(()) => self.status(),
            Err(why) => proto::error_line(&format!("cannot save the VPN apps: {why:#}")),
        }
    }

    /// Whether the record was changed.
    fn renew(&self, apps: &AppList, hold: bool) -> Result<bool, String> {
        let lift =
            |why: anyhow::Error| format!("cannot lift the protection of the VPN apps: {why:#}");
        if !hold {
            return self.runner.hold(None).map(|_| true).map_err(lift);
        }
        let Some(saved) = self.runner.saved_hold() else {
            return Ok(false);
        };
        let record = Hold::for_start(apps, Some(saved));
        let armed = self.runner.hold(Some(&record));
        armed
            .map(|_| true)
            .map_err(|why| format!("cannot keep the VPN apps offline: {why:#}"))
    }
}

/// Whether `caller` must not change the list of `active`: its owner is alive and does not let the caller in.
fn is_barred<O: Owner>(caller: &Caller, active: &Active<O>) -> bool {
    let barred = active.owner.alive() && !caller.may_change(&active.caller);
    if barred {
        tracing::warn!(
            "refused: process {} may not change the list of the owner {} of the tunnel",
            caller.pid,
            active.caller.pid
        );
    }
    barred
}
