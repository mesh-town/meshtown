//! Idle mode of this node: the switch, the common 20 s beat and the keepalive timer of a link.
//! While idle, a link writes its keepalive on the beat only, so all links wake the radio together.
//! The module does not decide when the node is idle and does not write the log: `set` tells the caller of a change.

use std::future::pending;
use std::sync::{LazyLock, Mutex, PoisonError};
use std::time::Duration;
use tokio::sync::watch;
use tokio::task::AbortHandle;
use tokio::time::{interval_at, Instant, Interval};

use crate::transport::net::task_label;

/// The period of the common beat.
pub const BEAT: Duration = Duration::from_secs(20);

/// How a link sends its keepalive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkMode {
    /// On the timer of the link.
    Normal,
    /// On the common beat: this node is idle.
    IdleHere,
}

pub fn link_mode(idle_here: bool) -> LinkMode {
    match idle_here {
        true => LinkMode::IdleHere,
        false => LinkMode::Normal,
    }
}

/// The idle switch and its beat counter.
pub struct IdleSwitch {
    on: watch::Sender<bool>,
    beat: watch::Sender<u64>,
    /// The beat task. The lock also orders the calls of `set`.
    task: Mutex<Option<AbortHandle>>,
}

impl IdleSwitch {
    pub fn new() -> IdleSwitch {
        IdleSwitch {
            on: watch::Sender::new(false),
            beat: watch::Sender::new(0),
            task: Mutex::new(None),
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
    fn start_beat(&self) -> AbortHandle {
        next_beat(&self.beat);
        let beat = self.beat.clone();
        let mut tick = interval_at(Instant::now() + BEAT, BEAT);
        let run = async move {
            loop {
                tick.tick().await;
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
}

impl Keepalive {
    pub fn new(watch: IdleWatch, period: Duration) -> Keepalive {
        Keepalive {
            watch,
            tick: interval_at(Instant::now() + period, period),
        }
    }

    /// Ends when the link must write its keepalive. Cancel safe: all the state is in `self`.
    pub async fn due(&mut self) {
        loop {
            let idle = *self.watch.mode.borrow() == LinkMode::IdleHere;
            tokio::select! {
                biased;
                _ = changed(&mut self.watch.mode) => self.tick.reset(),
                _ = changed(&mut self.watch.beat), if idle => return,
                _ = self.tick.tick(), if !idle => return,
            }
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
