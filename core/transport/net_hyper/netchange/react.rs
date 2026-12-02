//! Reaction to a network change: close sessions → `suspend` → `resume`.

use super::change::Change;
use super::source::{NetEvent, NetEvents};
use crate::node::output::say;
use crate::transport::net::stream::BoxFuture;
use crate::transport::net::transport::{NET_CHANGED, NET_LOST};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::watch;
use tokio::time::{sleep, sleep_until, Instant};

/// Hold-off from the first event: a burst of OS events merges into one reaction.
pub const SETTLE_WINDOW: Duration = Duration::from_millis(500);
/// Close code for a network change (close in meaning to `CODE_SILENT` = `0xFFFF_0002`).
pub const CODE_NET_CHANGED: u32 = 0xFFFF_0003;

/// Executor of the reaction (the real one is over the DHT, in tests a call recorder).
pub(crate) trait NetReact: Send + Sync {
    /// Close live sessions with a reason; how many were closed.
    fn close_sessions(&self, code: u32, reason: &[u8]) -> usize;
    fn suspend(&self) -> BoxFuture<'_, Result<(), String>>;
    fn resume(&self) -> BoxFuture<'_, Result<(), String>>;
}

/// How often a suspended DHT re-reads the network on its own, without waiting for a watcher event.
pub const RECHECK_ASLEEP: Duration = Duration::from_secs(15);

/// A DHT suspended this long without any recheck seeing a network is resumed anyway.
pub const FORCE_RESUME_ASLEEP: Duration = Duration::from_secs(180);

/// What the wait for the next event ended with.
enum Wait {
    Event(NetEvent),
    /// The source ran dry.
    Dry,
    /// `stop`, or its sender is gone.
    Stopped,
    /// Asleep for `FORCE_RESUME_ASLEEP` and no network seen.
    Forced,
}

/// Ticks every `RECHECK_ASLEEP` while asleep; never while awake.
async fn recheck_tick(asleep: bool) {
    if !asleep {
        return std::future::pending().await;
    }
    sleep(RECHECK_ASLEEP).await;
}

/// One round of the wait: an event, a stop, or a recheck tick (`Tick` — time to recheck).
enum Round {
    Done(Wait),
    Tick,
}

async fn wait_round(
    events: &mut dyn NetEvents,
    stop: &mut watch::Receiver<bool>,
    asleep: bool,
) -> Round {
    tokio::select! {
        e = events.next() => Round::Done(e.map_or(Wait::Dry, Wait::Event)),
        r = stop.changed() => { let _ = r; Round::Done(Wait::Stopped) }
        _ = recheck_tick(asleep) => Round::Tick,
    }
}

/// Waits for an event; while asleep also rechecks the network every `RECHECK_ASLEEP`.
async fn wait_event(
    events: &mut dyn NetEvents,
    stop: &mut watch::Receiver<bool>,
    since: Option<Instant>,
) -> Wait {
    if *stop.borrow() {
        return Wait::Stopped;
    }
    loop {
        if let Round::Done(w) = wait_round(events, stop, since.is_some()).await {
            return w;
        }
        if let Some(e @ NetEvent::Changed(_)) = events.recheck().await {
            return Wait::Event(e);
        }
        if since.is_some_and(|t| t.elapsed() >= FORCE_RESUME_ASLEEP) {
            return Wait::Forced;
        }
    }
}

/// Merges the events of the `SETTLE_WINDOW` window; the last one decides. The window is not extended.
async fn coalesce_event_burst(first: NetEvent, events: &mut dyn NetEvents) -> NetEvent {
    let deadline = Instant::now() + SETTLE_WINDOW;
    let mut last = first;
    loop {
        tokio::select! {
            _ = sleep_until(deadline) => return last,
            e = events.next() => match e {
                Some(e) => last = e,
                None => { sleep_until(deadline).await; return last }
            },
        }
    }
}

fn warn(what: &str, err: &str) {
    say("hyper", format!("{what}: {err}"));
}

async fn lost(react: &dyn NetReact, asleep: &mut Option<Instant>) {
    if asleep.is_some() {
        return;
    }
    let n = react.close_sessions(CODE_NET_CHANGED, NET_LOST.as_bytes());
    match react.suspend().await {
        Ok(()) => *asleep = Some(Instant::now()),
        Err(e) => warn("suspend failed", &e),
    }
    say("hyper", format!("network lost: closed {n} sessions"));
}

/// Closes the sessions and restarts the network side; how many sessions were closed.
async fn react_to_change(react: &dyn NetReact, asleep: &mut Option<Instant>) -> usize {
    let n = react.close_sessions(CODE_NET_CHANGED, NET_CHANGED.as_bytes());
    if asleep.is_none() {
        if let Err(e) = react.suspend().await {
            warn("suspend failed", &e);
        }
    }
    resume_or_stay_asleep(react, asleep).await;
    n
}

/// Awake after a successful `resume`; a failed one keeps the DHT asleep so that the rechecks go on.
async fn resume_or_stay_asleep(react: &dyn NetReact, asleep: &mut Option<Instant>) {
    match react.resume().await {
        Ok(()) => *asleep = None,
        Err(e) => {
            warn("resume failed", &e);
            *asleep = Some(Instant::now());
        }
    }
}

/// Nothing saw a network for too long: resume anyway (awake without a network is the state before `Lost`).
async fn forced_resume(react: &dyn NetReact, asleep: &mut Option<Instant>) {
    let secs = FORCE_RESUME_ASLEEP.as_secs();
    say(
        "hyper",
        format!("no network seen for {secs} s while suspended: resuming anyway"),
    );
    resume_or_stay_asleep(react, asleep).await;
}

fn changed_line(why: &Change, n: usize, ms: u128) -> String {
    format!("network changed ({why}): closed {n} sessions, resuming in {ms} ms")
}

async fn changed(why: &Change, react: &dyn NetReact, asleep: &mut Option<Instant>) {
    let t0 = Instant::now();
    let n = react_to_change(react, asleep).await;
    say("hyper", changed_line(why, n, t0.elapsed().as_millis()));
}

/// The source ended on its own: a suspended DHT must not stay suspended for good.
async fn source_ended(react: &dyn NetReact, asleep: Option<Instant>) {
    say("hyper", "network watcher stopped");
    if asleep.is_some() {
        warn_on_err("resume failed", react.resume().await);
        say("hyper", "network watcher stopped while suspended: resumed");
    }
}

fn warn_on_err(what: &str, r: Result<(), String>) {
    if let Err(e) = r {
        warn(what, &e);
    }
}

async fn react_to(event: NetEvent, react: &dyn NetReact, asleep: &mut Option<Instant>) {
    match event {
        NetEvent::Lost => lost(react, asleep).await,
        NetEvent::Changed(why) => changed(&why, react, asleep).await,
    }
}

/// The reaction loop; exits on `stop`, on a dropped sender, or when the source ran dry.
pub(crate) async fn react_loop(
    mut events: Box<dyn NetEvents>,
    react: Arc<dyn NetReact>,
    mut stop: watch::Receiver<bool>,
) {
    let mut asleep: Option<Instant> = None;
    loop {
        match wait_event(events.as_mut(), &mut stop, asleep).await {
            Wait::Stopped => return,
            Wait::Forced => forced_resume(react.as_ref(), &mut asleep).await,
            Wait::Dry => return source_ended(react.as_ref(), asleep).await,
            Wait::Event(first) => {
                let event = coalesce_event_burst(first, events.as_mut()).await;
                react_to(event, react.as_ref(), &mut asleep).await;
            }
        }
    }
}

#[cfg(test)]
#[path = "react_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "react_scenario_tests.rs"]
mod scenario_tests;
