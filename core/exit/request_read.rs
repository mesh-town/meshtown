//! Reading the request frame of an incoming exit stream.
//!
//! What it does: reads the first two bytes, then the name and port by their length, and parses them.
//! What it does not do: it does not check a right and does not write a reply (`server.rs`).

use tokio::io::AsyncReadExt;

use crate::node::output::{say, short_peer_id};
use crate::transport::net::{BoxRecv, PeerId};

use super::frame::parse_exit_request;

/// The request of the stream; `None` if it is cut or does not parse.
pub(super) async fn read_request(peer: &PeerId, recv: &mut BoxRecv) -> Option<(String, u16)> {
    let raw = read_request_raw(recv).await.ok()?;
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
