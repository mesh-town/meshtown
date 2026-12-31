//! The watcher of the membership list: recomputes the verdicts when the shared or the own replica
//! changes and on a timer (witnesses for new neighbours).
//!
//! What it does: one background task that calls `Access::refresh` and then `freeze_confirm`, when no
//! action runs. It notes the reconciliations of the shared replica for the waits of the freezes.
//! What it doesn't do: no tally (`runtime`) and no choice of records (`freeze_confirm`).

use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::sync::broadcast::error::{RecvError, TryRecvError};
use tokio::sync::broadcast::Receiver;
use tokio::task::AbortHandle;

use crate::node::output::say;
use crate::transport::net::{PeerId, ReplicaEvent};

use super::freeze_confirm::{confirm, Waits};
use super::runtime::Access;

const DEBOUNCE: Duration = Duration::from_millis(300);
const TICK: Duration = Duration::from_secs(60);

/// Starts the watcher; the first recompute publishes the view and lets the handshakes continue.
pub fn spawn_access(access: Arc<Access>) -> [AbortHandle; 1] {
    [crate::node::output::spawn(run_watch(access)).abort_handle()]
}

/// What a received event means for the loop.
enum Wake {
    Recompute,
    /// A reconciliation with this node succeeded: no recompute of its own.
    Synced(PeerId),
    Skip,
    Stop,
}

fn wake_of(event: Result<ReplicaEvent, RecvError>) -> Wake {
    match event {
        Ok(ReplicaEvent::LocalChange) | Ok(ReplicaEvent::RemoteChange) => Wake::Recompute,
        Err(RecvError::Lagged(_)) => Wake::Recompute,
        Err(RecvError::Closed) => Wake::Stop,
        Ok(ReplicaEvent::Synced {
            peer,
            outcome: Ok(_),
        }) => Wake::Synced(peer),
        Ok(_) => Wake::Skip,
    }
}

/// Drops the events queued while the debounce slept; gives the nodes of the reconciliations
/// among them.
fn drain(rx: &mut Receiver<ReplicaEvent>) -> Vec<PeerId> {
    let mut synced = Vec::new();
    loop {
        match rx.try_recv() {
            Ok(e) => synced.extend(peer_of(wake_of(Ok(e)))),
            Err(TryRecvError::Lagged(_)) => {}
            Err(_) => return synced,
        }
    }
}

fn peer_of(wake: Wake) -> Option<PeerId> {
    match wake {
        Wake::Synced(peer) => Some(peer),
        _ => None,
    }
}

/// Drops the queued events of both replicas and keeps the reconciliation of the shared one.
fn drain_both(
    shared: &mut Receiver<ReplicaEvent>,
    own: &mut Receiver<ReplicaEvent>,
    waits: &mut Waits,
) {
    drain(shared).into_iter().for_each(|p| waits.note_sync(p));
    drain(own);
}

/// Recomputes the verdicts and writes the missing freezes. An action writes its own freezes, so
/// the pass does not wait for it: it only recomputes then.
async fn pass(access: &Access, waits: &mut Waits, now: Instant) {
    let turn = access.try_acting();
    let verdicts = match access.refresh().await {
        Ok(v) => v,
        Err(e) => return say("access", format!("acl recompute failed: {e}")),
    };
    if turn.is_none() {
        return;
    }
    if let Err(e) = confirm(access, &verdicts, waits, now).await {
        say("access", format!("freeze write failed: {e}"));
    }
}

/// Waits for the next reason to recompute; `false` — a replica is gone, stop.
async fn next_wake(
    shared: &mut Receiver<ReplicaEvent>,
    own: &mut Receiver<ReplicaEvent>,
    tick: &mut tokio::time::Interval,
    waits: &mut Waits,
) -> bool {
    loop {
        let wake = tokio::select! {
            e = shared.recv() => wake_of(e),
            // The own replica does not reconcile with other nodes.
            e = own.recv() => match wake_of(e) {
                Wake::Synced(_) => Wake::Skip,
                other => other,
            },
            _ = tick.tick() => Wake::Recompute,
        };
        match wake {
            Wake::Recompute => return true,
            Wake::Stop => return false,
            Wake::Synced(peer) => waits.note_sync(peer),
            Wake::Skip => {}
        }
    }
}

async fn run_watch(access: Arc<Access>) {
    watch_every(access, TICK).await;
}

/// The loop of the watcher with the period of the timer as an argument; the first tick fires at once.
async fn watch_every(access: Arc<Access>, tick: Duration) {
    let mut shared = access.shared.subscribe();
    let mut own = access.own.subscribe();
    let mut tick = tokio::time::interval(tick);
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    let mut waits = Waits::default();
    while next_wake(&mut shared, &mut own, &mut tick, &mut waits).await {
        tokio::time::sleep(DEBOUNCE).await;
        drain_both(&mut shared, &mut own, &mut waits);
        pass(&access, &mut waits, Instant::now()).await;
    }
}

#[cfg(test)]
#[path = "watch_tests.rs"]
mod tests;
