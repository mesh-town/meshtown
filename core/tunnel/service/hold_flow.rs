//! How the session decides about the protection: arming it from the record at the start of the service, when a
//! tunnel is started, and lifting it by `release`. A part of `session`, apart to keep it short.

use std::time::{Duration, Instant};

use super::{Inner, Run, Runner, Sessions, Shared};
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

impl<R: Runner> Shared<R> {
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
            .is_some_and(|a| a.owner.alive() && a.pid != pid);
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
    pub(super) fn decide(&self, inner: &mut Inner<R::Owner>, run: &Run) -> Result<(), String> {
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
        let record = Hold::for_start(&run.apps, self.runner.saved_hold());
        let armed = self.runner.hold(Some(&record));
        armed.map_err(|why| format!("cannot keep the VPN apps offline: {why:#}"))
    }
}
