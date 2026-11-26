//! The one tunnel of the machine and who owns it. A request of the channel comes in with the pid of the program
//! behind the connection; the first program to start the tunnel owns it, and the tunnel goes down when it dies.

use std::future::Future;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::sync::watch;
use tokio_util::sync::CancellationToken;

use super::hold::Hold;
use super::proto::{self, Request, BUSY, CLOSING, NOT_OWNER};
use crate::tunnel::apps::AppList;
use crate::tunnel::parent;

/// A program whose life is watched; the handle stays valid as long as the value lives (a pid may be reused).
pub(crate) trait Owner: Send + Sync + 'static {
    fn alive(&self) -> bool;
}

/// What to bring up.
pub(crate) struct Run {
    pub(crate) socks: u16,
    pub(crate) apps: AppList,
    /// The programs stay offline while the tunnel is not up: the service arms the protection first.
    pub(crate) hold: bool,
}

/// Tells the session that the run found the physical interface and is going up.
#[derive(Clone)]
pub(crate) struct Up(Arc<dyn Fn(String) + Send + Sync>);

impl Up {
    pub(crate) fn ready(&self, iface: String) {
        (self.0)(iface)
    }
}

/// What the session works through: the system in the service, a fake in tests.
pub(crate) trait Runner: Send + Sync + 'static {
    type Owner: Owner;
    /// The handle of the program with this pid; none if it cannot be had.
    fn owner(&self, pid: u32) -> Option<Self::Owner>;
    /// The tunnel from start to the end of the run; ends when `stop` is cancelled, takes everything down first.
    fn run(
        &self,
        run: Run,
        stop: CancellationToken,
        up: Up,
    ) -> impl Future<Output = anyhow::Result<()>> + Send;
    /// The physical interface again, `previous` if it cannot be found.
    fn refresh(&self, previous: String) -> impl Future<Output = String> + Send;
    /// `Some`: arm the protection of the programs (again) and record it; `None`: lift it and erase the record.
    fn hold(&self, hold: Option<&Hold>) -> anyhow::Result<()>;
    /// The record of the protection; none if there is none or it cannot be read.
    fn saved_hold(&self) -> Option<Hold>;
}

enum State {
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
}

struct Inner<O> {
    state: State,
    iface: String,
    active: Option<Active<O>>,
    /// The service is stopping: no tunnel starts any more.
    closed: bool,
    /// Changes with every decision about the protection: a retry to arm it from the record gives way to a newer one.
    decided: u64,
}

struct Shared<R: Runner> {
    runner: R,
    period: Duration,
    inner: Mutex<Inner<R::Owner>>,
}

/// The sessions of the service: at most one tunnel.
pub(crate) struct Sessions<R: Runner> {
    shared: Arc<Shared<R>>,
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
        let inner = Inner {
            state: State::Idle,
            iface: String::new(),
            active: None,
            closed: false,
            decided: 0,
        };
        let shared = Shared {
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
            Ok(Request::Start { socks, apps, hold }) => {
                self.start(client_pid, Run { socks, apps, hold }).await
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

    /// Arms the protection from the record left by the last run, if there is one; when the system is not ready
    /// for it yet, tries again every period until it is, or until a start or a release decides otherwise.
    pub(crate) fn resume(&self) {
        let Some(saved) = self.shared.runner.saved_hold() else {
            return;
        };
        let decided = self.shared.lock().decided;
        if self.shared.arm(&saved).is_ok() {
            return;
        }
        let shared = self.shared.clone();
        crate::node::output::spawn(async move { shared.rearm(saved, decided).await });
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

impl<R: Runner> Shared<R> {
    fn lock(&self) -> std::sync::MutexGuard<'_, Inner<R::Owner>> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn status(&self) -> String {
        let inner = self.lock();
        let stopping = inner.active.as_ref().is_some_and(|a| a.stop.is_cancelled());
        let (state, reason) = match &inner.state {
            _ if stopping => ("stopping", ""),
            State::Idle => ("off", ""),
            State::Starting => ("starting", ""),
            State::Running => ("running", ""),
            State::Failed(why) => ("failed", why.as_str()),
        };
        proto::state_line(state, &inner.iface, reason)
    }

    /// Arms the protection from `hold`; a failure is logged.
    fn arm(&self, hold: &Hold) -> anyhow::Result<()> {
        let armed = self.runner.hold(Some(hold));
        if let Err(why) = &armed {
            tracing::warn!("cannot arm the protection of the VPN apps: {why:#}");
        }
        armed
    }

    async fn rearm(&self, hold: Hold, decided: u64) {
        loop {
            tokio::time::sleep(self.period).await;
            let inner = self.lock();
            if inner.closed || inner.decided != decided || self.arm(&hold).is_ok() {
                return;
            }
        }
    }

    /// `release`: lifts the protection and leaves the tunnel alone. Without a tunnel, or with one whose owner is
    /// dead, anyone may; otherwise only the owner.
    fn release(&self, pid: u32) -> String {
        let mut inner = self.lock();
        let stranger = inner
            .active
            .as_ref()
            .is_some_and(|a| a.owner.alive() && a.pid != pid);
        if stranger {
            return proto::error_line(NOT_OWNER);
        }
        inner.decided += 1;
        match self.runner.hold(None) {
            Ok(()) => {
                drop(inner);
                self.status()
            }
            Err(why) => proto::error_line(&format!(
                "cannot lift the protection of the VPN apps: {why:#}"
            )),
        }
    }

    /// The protection for a start with `run`, decided before the tunnel comes up: armed with the record of the
    /// run, or lifted. The error answer when the system refuses.
    fn decide(&self, inner: &mut Inner<R::Owner>, run: &Run) -> Result<(), String> {
        inner.decided += 1;
        if !run.hold {
            let lifted = self.runner.hold(None);
            return lifted
                .map_err(|why| format!("cannot lift the protection of the VPN apps: {why:#}"));
        }
        let record = Hold::for_start(&run.apps, self.runner.saved_hold());
        let armed = self.runner.hold(Some(&record));
        armed.map_err(|why| format!("cannot keep the VPN apps offline: {why:#}"))
    }

    /// `stop` without a tunnel: it is off for anyone, and a failure is acknowledged.
    fn idle_off(&self) -> String {
        let mut inner = self.lock();
        if matches!(inner.state, State::Failed(_)) {
            inner.state = State::Idle;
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
        if active.pid != pid || !active.owner.alive() {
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
        inner.state = State::Starting;
        inner.iface.clear();
        inner.active = Some(Active {
            pid,
            owner: owner.clone(),
            stop: stop.clone(),
            done: finished,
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
        Up(Arc::new(move |iface| {
            let mut inner = this.lock();
            if matches!(inner.state, State::Starting) {
                inner.state = State::Running;
                inner.iface = iface;
            }
        }))
    }

    fn finish(&self, result: anyhow::Result<()>) {
        let mut inner = self.lock();
        inner.active = None;
        inner.iface.clear();
        inner.state = match result {
            Ok(()) => State::Idle,
            Err(why) => State::Failed(format!("{why:#}").chars().take(300).collect()),
        };
    }
}

#[cfg(test)]
#[path = "session_tests.rs"]
mod tests;
