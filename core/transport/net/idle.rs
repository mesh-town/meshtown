//! Idle mode of this node: the switch, the common 20 s beat and the keepalive timer of a link.
//! While idle, a link writes its keepalive on the beat only, so all links wake the radio together.
//! A link to an idle node has its own mode: that node does the pings, and this node writes no keepalive.
//! The module does not decide when the node is idle and does not write the log: `set` tells the caller of a change.

use std::future::pending;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::Duration;
use tokio::sync::{watch, Notify};
use tokio::task::AbortHandle;
use tokio::time::{interval_at, Instant, Interval, MissedTickBehavior};

use crate::transport::net::{sleep_clock, task_label};

/// The period of the common beat.
pub const BEAT: Duration = Duration::from_secs(20);
/// How long a link with an idle side or with a node that can fall asleep may stay silent. It is longer than
/// three beats.
pub const IDLE_DEAD_AFTER: Duration = Duration::from_secs(75);

/// How a link sends its keepalive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkMode {
    /// On the timer of the link.
    Normal,
    /// On the common beat: this node is idle. `peer_aware`: the other node knows the idle mode.
    IdleHere { peer_aware: bool },
    /// The other node is idle and this node is not.
    IdleThere,
    /// The other node can fall asleep without a notice, and no node is idle now.
    SleeperThere,
}

impl LinkMode {
    /// How long a link in this mode may stay silent. `normal` is the limit of the link with no idle side.
    pub fn dead_after(self, normal: Duration) -> Duration {
        match self {
            LinkMode::Normal => normal,
            LinkMode::IdleHere { peer_aware: false } => normal,
            LinkMode::IdleHere { peer_aware: true } => IDLE_DEAD_AFTER,
            LinkMode::IdleThere => IDLE_DEAD_AFTER,
            LinkMode::SleeperThere => IDLE_DEAD_AFTER,
        }
    }

    /// No node on the link is idle.
    pub fn both_awake(self) -> bool {
        matches!(self, LinkMode::Normal | LinkMode::SleeperThere)
    }
}

/// What the mode of a link depends on.
#[derive(Clone, Copy, Debug)]
pub struct LinkIdle {
    pub idle_here: bool,
    /// The other node knows the idle mode.
    pub peer_aware: bool,
    /// The other node said that it is idle.
    pub peer_idle: bool,
    /// The other node can fall asleep without a notice.
    pub peer_sleeper: bool,
}

/// The idle state of this node has priority: two idle nodes must not both be silent.
pub fn link_mode(link: LinkIdle) -> LinkMode {
    if link.idle_here {
        let peer_aware = link.peer_aware;
        return LinkMode::IdleHere { peer_aware };
    }
    match (link.peer_idle, link.peer_sleeper) {
        (true, _) => LinkMode::IdleThere,
        (false, true) => LinkMode::SleeperThere,
        (false, false) => LinkMode::Normal,
    }
}

/// What ends the wait for the next keepalive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Source {
    Timer,
    Beat,
    Never,
}

fn source(mode: LinkMode) -> Source {
    match mode {
        LinkMode::Normal | LinkMode::SleeperThere => Source::Timer,
        LinkMode::IdleHere { .. } => Source::Beat,
        LinkMode::IdleThere => Source::Never,
    }
}

/// The idle switch and its beat counter.
pub struct IdleSwitch {
    on: watch::Sender<bool>,
    beat: watch::Sender<u64>,
    /// The beat task. The lock also orders the calls of `set`.
    task: Mutex<Option<AbortHandle>>,
    /// Tells the beat task that the device woke.
    woke: Arc<Notify>,
    /// Goes on while the device is asleep.
    clock: fn() -> Duration,
}

impl IdleSwitch {
    pub fn new() -> IdleSwitch {
        IdleSwitch::with_clock(sleep_clock::now)
    }

    fn with_clock(clock: fn() -> Duration) -> IdleSwitch {
        IdleSwitch {
            on: watch::Sender::new(false),
            beat: watch::Sender::new(0),
            task: Mutex::new(None),
            woke: Arc::default(),
            clock,
        }
    }

    /// Sets the state; `true` if it changed. `set(true)` needs a tokio runtime.
    pub fn set(&self, on: bool) -> bool {
        let mut task = self.task.lock().unwrap_or_else(PoisonError::into_inner);
        if self.is_on() == on {
            return false;
        }
        self.on.send_replace(on);
        match on {
            true => *task = Some(self.start_beat()),
            false => stop_beat(task.take()),
        }
        true
    }

    /// The device woke. In idle mode the beat comes at once if `BEAT` or more passed since the last one.
    /// `true`: the node is in idle mode and the beat task got the signal. `false`: nothing happened.
    pub fn wake(&self) -> bool {
        let on = self.is_on();
        if on {
            self.woke.notify_one();
        }
        on
    }

    pub fn is_on(&self) -> bool {
        *self.on.borrow()
    }

    pub fn watch(&self) -> watch::Receiver<bool> {
        self.on.subscribe()
    }

    pub fn beat(&self) -> watch::Receiver<u64> {
        self.beat.subscribe()
    }

    /// Beats once now, then every `BEAT`. The task serves all networks, so it has no network label.
    /// After a sleep of the process the missed beats give one beat, not a burst. The timer stops while
    /// the device is asleep, so `wake` can bring the beat forward and start the period again.
    fn start_beat(&self) -> AbortHandle {
        next_beat(&self.beat);
        let (beat, woke, clock) = (self.beat.clone(), self.woke.clone(), self.clock);
        let mut last = clock();
        let mut tick = interval_at(Instant::now() + BEAT, BEAT);
        tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
        let run = async move {
            loop {
                tokio::select! {
                    _ = tick.tick() => {}
                    _ = woke.notified() => {
                        // A signal from before the last beat gives no second beat.
                        if clock().saturating_sub(last) < BEAT {
                            continue;
                        }
                        tick.reset();
                    }
                }
                last = clock();
                next_beat(&beat);
            }
        };
        task_label::spawn(task_label::with_net(None, run)).abort_handle()
    }
}

impl Default for IdleSwitch {
    fn default() -> Self {
        Self::new()
    }
}

fn next_beat(beat: &watch::Sender<u64>) {
    beat.send_modify(|n| *n = n.wrapping_add(1));
}

fn stop_beat(task: Option<AbortHandle>) {
    if let Some(task) = task {
        task.abort();
    }
}

/// The switch of this process.
pub fn process() -> &'static IdleSwitch {
    static PROCESS: LazyLock<IdleSwitch> = LazyLock::new(IdleSwitch::new);
    &PROCESS
}

/// What one link reads: its mode and the beat.
#[derive(Clone)]
pub struct IdleWatch {
    pub mode: watch::Receiver<LinkMode>,
    pub beat: watch::Receiver<u64>,
}

impl IdleWatch {
    /// `Normal` for ever. The senders live in a static, so `changed()` never fails.
    pub fn normal() -> IdleWatch {
        static NORMAL: LazyLock<(watch::Sender<LinkMode>, watch::Sender<u64>)> =
            LazyLock::new(|| (watch::Sender::new(LinkMode::Normal), watch::Sender::new(0)));
        IdleWatch {
            mode: NORMAL.0.subscribe(),
            beat: NORMAL.1.subscribe(),
        }
    }
}

/// Waits for the next value; waits for ever if the sender is gone.
pub async fn changed<T>(rx: &mut watch::Receiver<T>) {
    if rx.changed().await.is_err() {
        pending::<()>().await;
    }
}

/// The keepalive timer of one write loop.
pub struct Keepalive {
    watch: IdleWatch,
    tick: Interval,
    /// The source of the last seen mode.
    source: Source,
}

impl Keepalive {
    pub fn new(watch: IdleWatch, period: Duration) -> Keepalive {
        let source = source(*watch.mode.borrow());
        Keepalive {
            watch,
            source,
            tick: interval_at(Instant::now() + period, period),
        }
    }

    /// Ends when the link must write its keepalive. Cancel safe: all the state is in `self`.
    pub async fn due(&mut self) {
        loop {
            tokio::select! {
                biased;
                _ = changed(&mut self.watch.mode) => self.follow_mode(),
                _ = changed(&mut self.watch.beat), if self.source == Source::Beat => return,
                _ = self.tick.tick(), if self.source == Source::Timer => return,
            }
        }
    }

    /// A new source starts a new period. A new mode with the same source keeps the period, so frequent
    /// changes cannot delay the keepalive.
    fn follow_mode(&mut self) {
        let now = source(*self.watch.mode.borrow());
        if now != self.source {
            self.source = now;
            self.tick.reset();
        }
    }

    /// Starts the period again after a write.
    pub fn wrote(&mut self) {
        self.tick.reset();
    }
}

#[cfg(test)]
#[path = "idle_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "idle_wake_tests.rs"]
mod wake_tests;
