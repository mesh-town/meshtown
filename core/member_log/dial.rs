//! Reads the log of another member over `meshtown/log/1`.
//!
//! What it does: dials the member on its own connection, asks, and passes the text on in parts.
//! What it does not do: it does not check the last line of the text, does not retry and does not keep the log.
//! A log is whole only when its last line says so: the reader of the parts checks that.

use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::mpsc;
use tokio::time::timeout;

use super::frame;
use crate::members::membership::Members;
use crate::transport::net::{BoxRecv, BoxSend, NetError, NetStack, PeerConn, PeerId, LOG};

/// The time for the connection, the request and the reply code together.
pub(crate) const REPLY_DEADLINE: Duration = Duration::from_secs(30);
/// A member that sends nothing for this long ends the transfer.
pub(crate) const IDLE_LIMIT: Duration = Duration::from_secs(30);
/// The most bytes of one log.
const MAX_BYTES: usize = 64 * 1024 * 1024;
const PART: usize = 64 * 1024;
const QUEUE: usize = 2;

/// Why there is no log to read.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum LogDialError {
    /// The member has no link or does not answer in time.
    Offline,
    /// This node does not accept the peer: it is blocked here, removed or not admitted, or this node left the town.
    DeniedByMe,
    /// There is no link, and the peer does not accept this node.
    DeniedByMember,
    /// The node does not serve logs.
    Unsupported,
    Closed,
    Busy,
    Empty,
    Failed(String),
}

#[derive(Clone, Copy)]
struct Limits {
    deadline: Duration,
    idle: Duration,
    max_bytes: usize,
}

impl Limits {
    fn working(deadline: Duration) -> Limits {
        Limits {
            deadline,
            idle: IDLE_LIMIT,
            max_bytes: MAX_BYTES,
        }
    }
}

/// Closes the connection on every way out.
struct Closing(Arc<dyn PeerConn>);

impl Drop for Closing {
    fn drop(&mut self) {
        self.0.close(0, b"log read ended");
    }
}

/// An accepted request: the text follows on `recv`.
struct Session {
    _conn: Closing,
    /// Kept open: the member can see an end of this side as an end of the request.
    _send: BoxSend,
    recv: BoxRecv,
}

/// The log of `peer` in parts. The channel closes when the text ends, stops or reaches the limit.
pub(crate) async fn read_member_log(
    stack: &NetStack,
    members: &Members,
    peer: PeerId,
    deadline: Duration,
) -> Result<mpsc::Receiver<Bytes>, LogDialError> {
    read_within(stack, members, peer, Limits::working(deadline)).await
}

async fn read_within(
    stack: &NetStack,
    members: &Members,
    peer: PeerId,
    limits: Limits,
) -> Result<mpsc::Receiver<Bytes>, LogDialError> {
    check_member(members, peer)?;
    let session = timeout(limits.deadline, request(stack, peer))
        .await
        .map_err(|_| LogDialError::Offline)??;
    let (tx, rx) = mpsc::channel(QUEUE);
    crate::node::output::spawn(pump(session, tx, limits));
    Ok(rx)
}

/// Only a member with access and a live connection gets a dial.
fn check_member(members: &Members, peer: PeerId) -> Result<(), LogDialError> {
    let access = members.access();
    match (access.allows(peer), members.is_member(peer)) {
        (false, _) => Err(LogDialError::DeniedByMe),
        (true, true) => Ok(()),
        (true, false) if access.denied_by(peer) => Err(LogDialError::DeniedByMember),
        (true, false) => Err(LogDialError::Offline),
    }
}

async fn request(stack: &NetStack, peer: PeerId) -> Result<Session, LogDialError> {
    let conn = Closing(stack.connect(peer, LOG).await.map_err(connect_error)?);
    let mut pair = conn.0.open().await.map_err(failed)?;
    pair.send
        .write_all(&[frame::VERSION])
        .await
        .map_err(failed)?;
    let mut reply = [0u8; 2];
    pair.recv.read_exact(&mut reply).await.map_err(failed)?;
    check_reply(reply)?;
    Ok(Session {
        _conn: conn,
        _send: pair.send,
        recv: pair.recv,
    })
}

fn connect_error(e: NetError) -> LogDialError {
    match e {
        NetError::Refused => LogDialError::Unsupported,
        NetError::NoRoute
        | NetError::Timeout
        | NetError::NoPath {
            answered: false, ..
        } => LogDialError::Offline,
        other => failed(other),
    }
}

/// The text goes to a terminal, so it keeps no control characters.
fn failed(e: impl std::fmt::Display) -> LogDialError {
    let why = e.to_string();
    LogDialError::Failed(why.chars().filter(|c| !c.is_control()).collect())
}

fn check_reply([version, code]: [u8; 2]) -> Result<(), LogDialError> {
    if version != frame::VERSION {
        return Err(failed(format!("unknown reply version {version}")));
    }
    match code {
        frame::CODE_OK => Ok(()),
        frame::CODE_REFUSED => Err(LogDialError::Closed),
        frame::CODE_NO_LOG => Err(LogDialError::Empty),
        frame::CODE_BUSY => Err(LogDialError::Busy),
        other => Err(failed(format!("the member answered code {other}"))),
    }
}

/// Moves the text to the channel. Returns on the end of the text, an error, silence, the limit or a
/// receiver that is gone.
async fn pump(mut session: Session, tx: mpsc::Sender<Bytes>, limits: Limits) {
    let mut left = limits.max_bytes;
    let mut buf = vec![0u8; PART];
    while left > 0 {
        let want = buf.len().min(left);
        let read = tokio::select! {
            () = tx.closed() => return,
            read = timeout(limits.idle, session.recv.read(&mut buf[..want])) => read,
        };
        let Ok(Ok(n @ 1..)) = read else { return };
        left -= n;
        if tx.send(Bytes::copy_from_slice(&buf[..n])).await.is_err() {
            return;
        }
    }
}

#[cfg(test)]
#[path = "dial_tests.rs"]
mod tests;
