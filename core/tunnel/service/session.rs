//! The one tunnel of the machine and who owns it. A request of the channel comes in with the pid of the program
//! behind the connection; the first program to start the tunnel owns it, and the tunnel goes down when it dies.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::sync::watch;
use tokio_util::sync::CancellationToken;

use super::proto::{self, Request, BUSY, CLOSING, NOT_OWNER};
use crate::tunnel::apps::{self, LiveList};
use crate::tunnel::parent;

enum SessionPhase {
    Idle,
    Starting,
    Running,
    Failed(String),
}

struct Active<O> {
    pid: u32,
    owner: Arc<O>,
    stop: CancellationToken,
    done: watch::Receiver<bool>,
    /// The list of the run: a `hold` request changes it while the tunnel runs.
    apps: LiveList,
}

struct SessionsState<O> {
    state: SessionPhase,
    iface: String,
    active: Option<Active<O>>,
    /// The service is stopping: no tunnel starts any more.
    closed: bool,
    /// Changes with every decision about the protection: a retry to arm it from the record gives way to a newer one.
    decided: u64,
}

struct SessionsShared<R: Runner> {
    runner: R,
    period: Duration,
    inner: Mutex<SessionsState<R::Owner>>,
}

/// The sessions of the service: at most one tunnel.
pub(crate) struct Sessions<R: Runner> {
    shared: Arc<SessionsShared<R>>,
}

/// What a try to start came to.
enum Try {
    Done(String),
    Wait(watch::Receiver<bool>),
}

impl<R: Runner> Sessions<R> {
    pub(crate) fn new(runner: R) -> Self {
        Self::with_period(runner, parent::PERIOD)
    }

    pub(crate) fn with_period(runner: R, period: Duration) -> Self {
        let inner = SessionsState {
            state: SessionPhase::Idle,
            iface: String::new(),
            active: None,
            closed: false,
            decided: 0,
        };
        let shared = SessionsShared {
            runner,
            period,
            inner: Mutex::new(inner),
        };
        Self {
            shared: Arc::new(shared),
        }
    }

    /// The answer line to the request `line` of the program `client_pid`; `stop` waits for the end of the run.
    pub(crate) async fn handle(&self, client_pid: u32, line: &str) -> String {
        match proto::parse(line) {
            Err(why) => proto::error_line(&why),
            Ok(Request::Status) => self.shared.status(),
            Ok(Request::Stop) => self.stop(client_pid).await,
            Ok(Request::Reload) => self.reload(client_pid).await,
            Ok(Request::Release) => self.shared.release(client_pid),
            Ok(Request::Hold { apps, hold }) => self.shared.update_hold(&apps, hold),
            Ok(Request::Start { socks, apps, hold }) => {
                self.start(
                    client_pid,
                    Run {
                        socks,
                        apps: apps::live(apps),
                        hold,
                    },
                )
                .await
            }
        }
    }

    async fn start(&self, pid: u32, run: Run) -> String {
        let mut run = Some(run);
        loop {
            match self.shared.try_start(pid, &mut run) {
                Try::Done(answer) => return answer,
                Try::Wait(mut done) => {
                    let _ = done.wait_for(|d| *d).await;
                }
            }
        }
    }

    /// Takes the tunnel down, whoever owns it, and waits for the end of the run; the service is stopping.
    pub(crate) async fn shutdown(&self) {
        let active = self.close();
        let Some((stop, mut done)) = active else {
            return;
        };
        stop.cancel();
        let _ = done.wait_for(|d| *d).await;
    }

    /// Marks the sessions closed; the tunnel that is on, if any (its stop and end).
    fn close(&self) -> Option<(CancellationToken, watch::Receiver<bool>)> {
        let mut inner = self.shared.lock();
        inner.closed = true;
        let active = inner.active.as_ref();
        active.map(|a| (a.stop.clone(), a.done.clone()))
    }

    async fn stop(&self, pid: u32) -> String {
        let (stop, mut done) = match self.shared.owned_by(pid) {
            Ok(None) => return self.shared.idle_off(),
            Ok(Some(owned)) => owned,
            Err(answer) => return answer,
        };
        stop.cancel();
        let _ = done.wait_for(|d| *d).await;
        proto::state_line("off", "", "")
    }

    async fn reload(&self, pid: u32) -> String {
        match self.shared.owned_by(pid) {
            Ok(Some(_)) => self.refresh().await,
            Ok(None) => self.shared.status(),
            Err(answer) => answer,
        }
    }

    async fn refresh(&self) -> String {
        let previous = self.shared.lock().iface.clone();
        let now = self.shared.runner.refresh(previous).await;
        self.shared.lock().iface = now;
        self.shared.status()
    }
}

impl<R: Runner> SessionsShared<R> {
    fn lock(&self) -> std::sync::MutexGuard<'_, SessionsState<R::Owner>> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn status(&self) -> String {
        let inner = self.lock();
        let stopping = inner.active.as_ref().is_some_and(|a| a.stop.is_cancelled());
        let (state, reason) = match &inner.state {
            _ if stopping => ("stopping", ""),
            SessionPhase::Idle => ("off", ""),
            SessionPhase::Starting => ("starting", ""),
            SessionPhase::Running => ("running", ""),
            SessionPhase::Failed(why) => ("failed", why.as_str()),
        };
        proto::state_line(state, &inner.iface, reason)
    }

    /// `stop` without a tunnel: it is off for anyone, and a failure is acknowledged.
    fn idle_off(&self) -> String {
        let mut inner = self.lock();
        if matches!(inner.state, SessionPhase::Failed(_)) {
            inner.state = SessionPhase::Idle;
        }
        proto::state_line("off", "", "")
    }

    /// The tunnel of `pid` (its stop and end), `None` without a tunnel, the answer to give to a stranger.
    #[allow(clippy::type_complexity)]
    fn owned_by(
        &self,
        pid: u32,
    ) -> Result<Option<(CancellationToken, watch::Receiver<bool>)>, String> {
        let inner = self.lock();
        let Some(active) = &inner.active else {
            return Ok(None);
        };
        let alive = active.owner.alive();
        if active.pid != pid || !alive {
            tracing::warn!(
                "refused: process {pid} is not the owner {} of the tunnel (owner alive: {alive})",
                active.pid
            );
            return Err(proto::error_line(NOT_OWNER));
        }
        Ok(Some((active.stop.clone(), active.done.clone())))
    }

    /// Starts the run in `slot`, or says why not; a tunnel of a dead owner is told to stop and waited for, and
    /// the run stays in `slot` for another try.
    fn try_start(self: &Arc<Self>, pid: u32, slot: &mut Option<Run>) -> Try {
        let mut inner = self.lock();
        if inner.closed {
            return Try::Done(proto::error_line(CLOSING));
        }
        if let Some(active) = &inner.active {
            return self.busy_or_wait(active);
        }
        let (Some(owner), Some(run)) = (self.runner.owner(pid), slot.take()) else {
            return Try::Done(proto::error_line("cannot open the process of the client"));
        };
        if let Err(why) = self.decide(&mut inner, &run) {
            return Try::Done(proto::error_line(&why));
        }
        let (stop, (done, finished)) = (CancellationToken::new(), watch::channel(false));
        let owner = Arc::new(owner);
        inner.state = SessionPhase::Starting;
        inner.iface.clear();
        inner.active = Some(Active {
            pid,
            owner: owner.clone(),
            stop: stop.clone(),
            done: finished,
            apps: run.apps.clone(),
        });
        drop(inner);
        self.launch(owner, pid, run, stop, done);
        Try::Done(self.status())
    }

    fn busy_or_wait(&self, active: &Active<R::Owner>) -> Try {
        if active.owner.alive() {
            return Try::Done(proto::error_line(BUSY));
        }
        active.stop.cancel();
        Try::Wait(active.done.clone())
    }

    fn launch(
        self: &Arc<Self>,
        owner: Arc<R::Owner>,
        pid: u32,
        run: Run,
        stop: CancellationToken,
        done: watch::Sender<bool>,
    ) {
        let watching = parent::watch(pid, stop.clone(), self.period, move |_| owner.alive());
        crate::node::output::spawn(watching);
        let this = self.clone();
        let up = this.up();
        crate::node::output::spawn(async move {
            let result = this.runner.run(run, stop.clone(), up).await;
            stop.cancel();
            this.finish(result);
            let _ = done.send(true);
        });
    }

    fn up(self: &Arc<Self>) -> Up {
        let this = self.clone();
        let sessions = self.clone();
        Up {
            ready: Arc::new(move |iface| {
                let mut inner = this.lock();
                if matches!(inner.state, SessionPhase::Starting) {
                    inner.state = SessionPhase::Running;
                    inner.iface = iface;
                }
            }),
            closing: Arc::new(move || sessions.lock().closed),
        }
    }

    fn finish(&self, result: anyhow::Result<()>) {
        match &result {
            Ok(()) => tracing::info!("the tunnel run ended"),
            Err(why) => tracing::warn!("the tunnel run ended with an error: {why:#}"),
        }
        let mut inner = self.lock();
        inner.active = None;
        inner.iface.clear();
        inner.state = match result {
            Ok(()) => SessionPhase::Idle,
            Err(why) => SessionPhase::Failed(format!("{why:#}").chars().take(300).collect()),
        };
    }
}

#[path = "session_runner.rs"]
mod session_runner;
pub(crate) use session_runner::{Owner, Run, Runner, Up};

#[path = "hold_flow.rs"]
mod hold_flow;

#[cfg(test)]
#[path = "session_tests.rs"]
mod tests;
