//! A reconciliation session of one replica over an already open `REPLICA` stream (the caller does the handshake).
//! The frame order is strictly alternating: dialer `Summary` → acceptor `Summary`, `Entries…`, `Done` →
//! dialer `Entries…`, `Done`. The state lock is not held across an `await`.

use super::entry::{check, WireEntry};
use super::quota::{Intake, Known, Merged};
use super::state::{ReplicaState, WriterSum};
use super::wire::{
    batches, summary_frames, Frame, MAX_SESSION_ENTRIES, PROTO_VERSION, SESSION_TIMEOUT,
};
use crate::members::sync::flood::wire::MAX_FRAME_BYTES;
use crate::members::sync::framing::{read_framed, write_framed};
use crate::transport::net::error::{NetError, NetResult};
use crate::transport::net::stream::StreamPair;
use std::future::Future;
use std::io::{Error, ErrorKind};
use std::sync::{Mutex, MutexGuard};
use tokio::io::{AsyncRead, AsyncWrite};

/// The result of a session from one side: verified entries received, sent, dropped by the check, whether the map changed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct SessionTally {
    pub received: u64,
    pub sent: u64,
    pub rejected: u32,
    pub changed: bool,
}

pub(crate) async fn run_dialer(
    pair: &mut StreamPair,
    state: &Mutex<ReplicaState>,
    known: Known,
) -> NetResult<SessionTally> {
    dial(&mut pair.recv, &mut pair.send, state, known).await
}

pub(crate) async fn run_acceptor(
    pair: &mut StreamPair,
    state: &Mutex<ReplicaState>,
    known: Known,
) -> NetResult<SessionTally> {
    accept(&mut pair.recv, &mut pair.send, state, known).await
}

pub(crate) async fn dial<R, W>(
    recv: &mut R,
    send: &mut W,
    state: &Mutex<ReplicaState>,
    known: Known,
) -> NetResult<SessionTally>
where
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin,
{
    let mut side = Side::new(recv, send, state, known);
    within_timeout(async {
        side.send_summary().await?;
        let theirs = side.read_summary().await?;
        side.read_entries().await?;
        side.send_missing(&theirs).await?;
        Ok(side.tally)
    })
    .await
}

pub(crate) async fn accept<R, W>(
    recv: &mut R,
    send: &mut W,
    state: &Mutex<ReplicaState>,
    known: Known,
) -> NetResult<SessionTally>
where
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin,
{
    let mut side = Side::new(recv, send, state, known);
    within_timeout(async {
        let theirs = side.read_summary().await?;
        side.send_summary().await?;
        side.send_missing(&theirs).await?;
        side.read_entries().await?;
        Ok(side.tally)
    })
    .await
}

async fn within_timeout<F: Future<Output = NetResult<SessionTally>>>(
    run: F,
) -> NetResult<SessionTally> {
    tokio::time::timeout(SESSION_TIMEOUT, run)
        .await
        .map_err(|_| NetError::Timeout)?
}

fn unexpected() -> NetError {
    NetError::Io(Error::new(ErrorKind::InvalidData, "frame out of order"))
}

impl SessionTally {
    /// Counts the result of one entry.
    fn count(&mut self, merged: Merged) {
        match merged {
            Merged::Refused => self.rejected += 1,
            Merged::Changed | Merged::Kept => {
                self.received += 1;
                self.changed |= merged == Merged::Changed;
            }
        }
    }
}

struct Side<'a, R, W> {
    recv: &'a mut R,
    send: &'a mut W,
    state: &'a Mutex<ReplicaState>,
    tally: SessionTally,
    /// The limits for what arrives, with the known authors fixed for the session.
    intake: Intake,
    /// How many entries arrived in the session (with dropped ones): the limit `MAX_SESSION_ENTRIES`.
    arrived: usize,
}

impl<'a, R: AsyncRead + Unpin, W: AsyncWrite + Unpin> Side<'a, R, W> {
    fn new(recv: &'a mut R, send: &'a mut W, state: &'a Mutex<ReplicaState>, known: Known) -> Self {
        let intake = state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .intake(known);
        Side {
            intake,
            recv,
            send,
            state,
            tally: SessionTally::default(),
            arrived: 0,
        }
    }

    fn lock(&self) -> MutexGuard<'a, ReplicaState> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    async fn send_summary(&mut self) -> NetResult<()> {
        let writers = self.lock().summary();
        for frame in summary_frames(writers) {
            write_framed(self.send, &frame, MAX_FRAME_BYTES).await?;
        }
        Ok(())
    }

    /// Collects the parts up to the final `Summary`; more authors than `MAX_SESSION_ENTRIES` — `Refused`.
    async fn read_summary(&mut self) -> NetResult<Vec<WriterSum>> {
        let mut writers = Vec::new();
        loop {
            let (part, last) = self.read_summary_frame().await?;
            writers.extend(part);
            if writers.len() > MAX_SESSION_ENTRIES {
                return Err(NetError::Refused);
            }
            if last {
                return Ok(writers);
            }
        }
    }

    /// One summary frame and whether it is the last one.
    async fn read_summary_frame(&mut self) -> NetResult<(Vec<WriterSum>, bool)> {
        match read_framed(self.recv, MAX_FRAME_BYTES).await? {
            Frame::SummaryPart(part) => Ok((part, false)),
            Frame::Summary { version, writers } if version == PROTO_VERSION => Ok((writers, true)),
            Frame::Summary { .. } => Err(NetError::Refused),
            _ => Err(unexpected()),
        }
    }

    async fn send_missing(&mut self, theirs: &[WriterSum]) -> NetResult<()> {
        let mut missing = self.lock().missing_for(theirs);
        // The other side refuses more entries than this. The cut falls on the authors with the most entries.
        missing.truncate(MAX_SESSION_ENTRIES);
        let total = missing.len();
        for batch in batches(missing) {
            write_framed(self.send, &Frame::Entries(batch), MAX_FRAME_BYTES).await?;
        }
        write_framed(
            self.send,
            &Frame::Done { sent: total as u32 },
            MAX_FRAME_BYTES,
        )
        .await?;
        self.tally.sent = total as u64;
        Ok(())
    }

    async fn read_entries(&mut self) -> NetResult<()> {
        loop {
            match read_framed(self.recv, MAX_FRAME_BYTES).await? {
                Frame::Entries(batch) => self.absorb(batch)?,
                Frame::Done { .. } => return Ok(()),
                Frame::Summary { .. } | Frame::SummaryPart(_) => return Err(unexpected()),
            }
        }
    }

    /// Checks and merges a batch under the lock; beyond the session's entry limit — `Refused`.
    fn absorb(&mut self, batch: Vec<WireEntry>) -> NetResult<()> {
        self.arrived += batch.len();
        if self.arrived > MAX_SESSION_ENTRIES {
            return Err(NetError::Refused);
        }
        if batch.is_empty() {
            return Ok(());
        }
        // Not `self.lock()`: the loop writes the tally and the limits while it holds the state.
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let id = state.id();
        for w in batch {
            let merged = match check(&id, &w) {
                Ok(_) => state.merge_limited(w, &mut self.intake),
                Err(_) => Merged::Refused,
            };
            self.tally.count(merged);
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "session_tests.rs"]
mod tests;
