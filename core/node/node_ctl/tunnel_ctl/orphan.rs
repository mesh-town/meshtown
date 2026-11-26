//! A start that was taken back while the helper's start was still going on. The start itself cannot be
//! interrupted (the password window answers when the user does), so it is left to finish. When it returns with a
//! way to take the start back (the open password window is closed), that is used at once and the orphan ends;
//! otherwise a helper that comes up after all is stopped as soon as it answers `status`. Until then a new start
//! does not open a second window.

use std::time::Duration;

use tokio::time::Instant;

use super::ctl::{joined, SpawnTask, TunnelCtl};
use super::halt::Halt;
use super::links::{HelperLink, Rebind, Route, Session};
use super::status::TunnelStatus;
use crate::tunnel::elevate::{Elevate, LateRefusal};
use crate::tunnel::launch;

/// How long a helper that may come up is waited for after its start returned.
const LATE_WAIT: Duration = Duration::from_secs(60);
/// The pause between two looks while a new start waits for the old one.
const LOOK_PAUSE: Duration = Duration::from_secs(1);

pub(super) struct Orphan {
    /// The start that has not returned yet.
    task: Option<SpawnTask>,
    late: Option<LateRefusal>,
    session: Session,
    since: Instant,
}

impl Orphan {
    /// A start still waiting for the user; once it returns it is taken back if it can be.
    pub(super) fn pending(task: SpawnTask, session: Session) -> Self {
        Self {
            task: Some(task),
            late: None,
            session,
            since: Instant::now(),
        }
    }

    /// A start that returned: the helper may be coming up.
    pub(super) fn started(session: Session) -> Self {
        Self {
            task: None,
            late: None,
            session,
            since: Instant::now(),
        }
    }
}

/// Where the start that was taken back is.
enum Start {
    Waiting,
    Failed,
    Returned,
}

impl<E: Elevate + 'static, L: HelperLink, R: Rebind, N: Route> TunnelCtl<E, L, R, N> {
    /// A helper that may still come up after its start was taken back (state file not there yet) is watched for.
    pub(super) fn watch_late_helper(&self) {
        let mut inner = self.lock();
        if let Some(session) = inner.session.clone() {
            inner.orphan = Some(Orphan::started(session));
        }
    }

    pub(super) fn has_orphan(&self) -> bool {
        self.lock().orphan.is_some()
    }

    /// Waits until the taken-back start is over; `false` when the wish for "off" came meanwhile.
    pub(super) async fn drain_orphan(&self) -> bool {
        while self.has_orphan() {
            self.reap().await;
            if !self.has_orphan() {
                break;
            }
            tokio::select! {
                _ = self.shared.wish_off() => return false,
                _ = tokio::time::sleep(LOOK_PAUSE) => {}
            }
        }
        true
    }

    /// Makes the sockets plain (`unbind`) while the taken-back start is looked at every `LOOK_PAUSE`: the restart
    /// of the slots may take long and must not keep a returned start (its window) or a helper that came up
    /// waiting. Without an orphan this is just `unbind`.
    pub(super) async fn unbind_reaping(&self, status: TunnelStatus) {
        let unbind = self.unbind(status);
        tokio::pin!(unbind);
        while self.has_orphan() {
            tokio::select! {
                _ = &mut unbind => return,
                _ = tokio::time::sleep(LOOK_PAUSE) => self.reap().await,
            }
        }
        unbind.await
    }

    /// One look at the taken-back start: the orphan stays until it is over.
    pub(super) async fn reap(&self) {
        let Some(mut orphan) = self.lock().orphan.take() else {
            return;
        };
        if !self.is_over(&mut orphan).await {
            self.lock().orphan = Some(orphan);
        }
    }

    async fn is_over(&self, orphan: &mut Orphan) -> bool {
        match self.start_returned(orphan).await {
            Start::Waiting => return false,
            Start::Failed => return true,
            Start::Returned => {}
        }
        // The helper said why it could not start (this start's file: the old one went before the start).
        if launch::read_start_error(&self.dir).is_some() {
            return true;
        }
        if orphan.since.elapsed() > LATE_WAIT {
            return self.give_up(orphan);
        }
        if self.link.status(&orphan.session).await.is_err() {
            return false;
        }
        self.stop_late(&orphan.session).await
    }

    async fn start_returned(&self, orphan: &mut Orphan) -> Start {
        let Some(task) = &orphan.task else {
            return Start::Returned;
        };
        if !task.is_finished() {
            return Start::Waiting;
        }
        let done = joined(orphan.task.take().expect("checked above").await);
        orphan.since = Instant::now();
        orphan.late = done.ok();
        match orphan.late.is_some() {
            true => Self::take_back(orphan),
            false => Start::Failed,
        }
    }

    /// The start returned: taken back for good when it can be, else the helper is still waited for.
    fn take_back(orphan: &mut Orphan) -> Start {
        let cancelled = orphan.late.as_ref().is_some_and(|late| late.cancel());
        match cancelled {
            true => Start::Failed,
            false => Start::Returned,
        }
    }

    fn give_up(&self, orphan: &Orphan) -> bool {
        if let Some(late) = &orphan.late {
            late.cancel();
        }
        true
    }

    pub(super) async fn stop_late(&self, session: &Session) -> bool {
        match self.halt(session).await {
            Halt::Gone => {
                self.lift_protection(Some(session.clone())).await;
                true
            }
            Halt::Crashed => {
                self.set(TunnelStatus::NeedsRepair);
                true
            }
            Halt::Held => false,
        }
    }
}
