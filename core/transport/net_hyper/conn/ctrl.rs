//! Control stream of a session: two loops (reading frames with a silence check and writing with pings).
//! The loops hold the shared state `HyperSessionState`, not the `HyperConn` handle, otherwise the last handle would never die.

use super::read_limit::ReadLimit;
use super::{HyperSessionState, CODE_SILENT, DEAD_AFTER, PING_EVERY};
use crate::transport::net::closed::wait_until_closed;
use crate::transport::net::idle::Keepalive;
use crate::transport::net_hyper::wire::{read_ctrl, write_ctrl, Ctrl};
use std::io;
use std::sync::Arc;
use tokio::io::{AsyncWrite, AsyncWriteExt, ReadHalf, WriteHalf};
use tokio::sync::mpsc;
use tokio::time::timeout;
use townjump_dht::Duplex;

type CtrlStream = Box<dyn Duplex>;

/// Starts both loops over a control stream that has passed `Ack`.
pub(super) fn spawn(
    core: Arc<HyperSessionState>,
    ctrl: CtrlStream,
    out: mpsc::UnboundedReceiver<Ctrl>,
) {
    let (r, w) = tokio::io::split(ctrl);
    crate::node::output::spawn(read_loop(core.clone(), r));
    crate::node::output::spawn(write_loop(core, w, out));
}

async fn read_loop(core: Arc<HyperSessionState>, mut r: ReadHalf<CtrlStream>) {
    let mut closed = core.subscribe();
    let mut limit = ReadLimit::new(&core.idle);
    let ping = || {
        core.send(Ctrl::Ping);
    };
    loop {
        let read_outcome = tokio::select! {
            biased;
            _ = wait_until_closed(&mut closed) => return,
            read_outcome = limit.guard(&core.idle, ping, read_ctrl(&mut r)) => read_outcome,
        };
        if !on_read_outcome(&core, read_outcome) {
            return;
        }
    }
}

/// `false` — the session is closed, the loop ends.
fn on_read_outcome(core: &HyperSessionState, read_outcome: Option<io::Result<Ctrl>>) -> bool {
    match read_outcome {
        Some(Ok(Ctrl::Ping)) => core.send(Ctrl::Pong),
        Some(Ok(Ctrl::Pong)) => true,
        Some(Ok(Ctrl::Idle { on })) => {
            core.set_peer_idle(on);
            true
        }
        Some(Ok(Ctrl::Close { code, reason })) => {
            core.close_remote(code, &reason);
            false
        }
        Some(Err(_)) => {
            core.close_remote(0, "read ended".as_bytes());
            false
        }
        None => {
            core.close_local(CODE_SILENT, "no frames for too long".as_bytes());
            false
        }
    }
}

async fn write_loop(
    core: Arc<HyperSessionState>,
    mut w: WriteHalf<CtrlStream>,
    mut out: mpsc::UnboundedReceiver<Ctrl>,
) {
    let mut closed = core.subscribe();
    let mut idle_changes = core.idle.changes();
    let mut keepalive = Keepalive::new(core.idle.watch(), PING_EVERY);
    // What this session told the other side. A session that starts in idle mode has told nothing yet.
    let mut told = false;
    tell_idle(&core, &mut told);
    loop {
        let frame = tokio::select! {
            biased;
            f = out.recv() => f,
            _ = wait_until_closed(&mut closed) => None,
            _ = idle_changes.next() => {
                tell_idle(&core, &mut told);
                continue;
            }
            _ = keepalive.due() => Some(Ctrl::Ping),
        };
        if !write_next(&core, &mut w, frame).await {
            break;
        }
    }
    end_stream(&mut w).await;
}

/// Updates the mode and queues `Idle` if the other side knows the idle mode and has old information.
/// The `Ping` after `Idle { on: true }` gets an answer, which shows that the other side is there.
fn tell_idle(core: &HyperSessionState, told: &mut bool) {
    core.idle.recompute();
    let on = core.idle.idle_here();
    if !core.idle.peer_aware() || on == *told {
        return;
    }
    *told = on;
    core.send(Ctrl::Idle { on });
    if on {
        core.send(Ctrl::Ping);
    }
}

/// Ends the write side of the stream. A peer that never acknowledges the tail cannot hold the loop longer than
/// `DEAD_AFTER`; the stream is then dropped, as after a failed write.
async fn end_stream<W: AsyncWrite + Unpin>(w: &mut W) {
    let _ = timeout(DEAD_AFTER, w.shutdown()).await;
}

/// Writes a frame; `false` — no more writing is needed (the last frame, an error or a close).
async fn write_next(
    core: &HyperSessionState,
    w: &mut WriteHalf<CtrlStream>,
    frame: Option<Ctrl>,
) -> bool {
    let Some(frame) = frame else { return false };
    let last = matches!(frame, Ctrl::Close { .. });
    if write_one(w, &frame).await.is_err() {
        core.close_remote(0, "write failed".as_bytes());
        return false;
    }
    !last
}

/// Writes one frame without `flush`: flush waits for the peer to acknowledge everything written, not for the
/// send, and the frame is already queued by the transport. The final `shutdown` drains the tail.
async fn write_one<W: AsyncWrite + Unpin>(w: &mut W, frame: &Ctrl) -> io::Result<()> {
    timeout(DEAD_AFTER, write_ctrl(w, frame))
        .await
        .unwrap_or_else(|_| Err(io::ErrorKind::TimedOut.into()))
}

#[cfg(test)]
#[path = "ctrl_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "ctrl_idle_tests.rs"]
mod idle_tests;

#[cfg(test)]
#[path = "ctrl_aware_tests.rs"]
mod aware_tests;

#[cfg(test)]
#[path = "ctrl_silence_tests.rs"]
mod silence_tests;

#[cfg(test)]
#[path = "ctrl_sleeper_tests.rs"]
mod sleeper_tests;
