//! Restarting an in-flight dial attempt when the dial gate changes.
//!
//! An attempt started before a network change waits on sockets bound to the old network. When the gate
//! closes (`hold_dials`) the attempt is dropped and, once the gate is open again, started anew.

use crate::transport::net::error::NetResult;
use std::future::Future;
use std::time::Duration;
use tokio::sync::watch;
use tokio::time::timeout;

/// Runs `attempt` while the gate is open; any change of the gate drops the running attempt and starts it again
/// after the gate is open. The number of restarts is not limited: the caller's timeout bounds the whole dial.
/// If the gate's sender is gone the attempt just runs to its end.
pub(super) async fn restart_on_gate_change<T, F, Fut>(
    mut gate: watch::Receiver<bool>,
    mut attempt: F,
) -> NetResult<T>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = NetResult<T>>,
{
    let mut watching = true;
    loop {
        let _ = gate.wait_for(|open| *open).await;
        let run = attempt();
        tokio::pin!(run);
        let finished = loop {
            tokio::select! {
                biased;
                changed = gate.changed(), if watching => {
                    if changed.is_ok() {
                        break None;
                    }
                    watching = false;
                }
                out = &mut run => break Some(out),
            }
        };
        if let Some(out) = finished {
            return out;
        }
    }
}

/// Ends when the gate stays closed for `limit` without a break. If the gate's sender is gone it never ends.
pub(super) async fn held_too_long(mut gate: watch::Receiver<bool>, limit: Duration) {
    // `map(drop)` releases the read lock of the gate before the next wait.
    while gate.wait_for(|open| !*open).await.map(drop).is_ok() {
        match timeout(limit, gate.wait_for(|open| *open)).await {
            Err(_) => return,
            Ok(Err(_)) => break,
            Ok(Ok(_)) => {}
        }
    }
    std::future::pending().await
}
