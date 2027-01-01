//! Reading the request frame of an incoming exit stream.
//!
//! What it does: reads the first two bytes, then the name and port by their length, within one deadline for
//! the whole frame, and parses them. It also reads and drops the frame of a refused stream.
//! What it does not do: it does not check a right and does not write a reply (`server.rs`).

use std::time::Duration;

use tokio::io::AsyncReadExt;
use tokio::time::timeout;

use crate::node::output::{say, short_peer_id};
use crate::transport::net::{BoxRecv, PeerId};

use super::frame::parse_exit_request;

/// Deadline for the whole request frame, not for each read.
pub(super) const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);

/// Deadline for the frame of a refused stream.
pub(super) const DISCARD_TIMEOUT: Duration = Duration::from_secs(2);

/// The request of the stream; `None` if it is cut, late, or does not parse.
pub(super) async fn read_request(peer: &PeerId, recv: &mut BoxRecv) -> Option<(String, u16)> {
    let raw = timeout(REQUEST_TIMEOUT, read_request_raw(recv))
        .await
        .ok()?
        .ok()?;
    parse_exit_request(&raw)
        .inspect_err(|e| {
            say(
                "exit",
                format!(
                    "{}: request could not be parsed: {e:#}",
                    short_peer_id(peer)
                ),
            );
        })
        .ok()
}

/// Reads one request frame and drops it, whatever the result.
pub(super) async fn discard_request(recv: &mut BoxRecv) {
    let _ = timeout(DISCARD_TIMEOUT, read_request_raw(recv)).await;
}

/// Reads the raw bytes of the request frame: first two bytes, then the name and port by their length.
/// A read error is not distinguished further: the caller replies `EXIT_CODE_BAD_REQUEST` without details.
async fn read_request_raw(recv: &mut BoxRecv) -> std::result::Result<Vec<u8>, ()> {
    let mut head = [0u8; 2];
    recv.read_exact(&mut head).await.map_err(|_| ())?;
    let mut tail = vec![0u8; usize::from(head[1]) + 2];
    recv.read_exact(&mut tail).await.map_err(|_| ())?;
    let mut raw = head.to_vec();
    raw.extend_from_slice(&tail);
    Ok(raw)
}

#[cfg(test)]
#[path = "request_read_tests.rs"]
mod tests;
