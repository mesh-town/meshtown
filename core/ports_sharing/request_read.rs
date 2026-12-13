//! Reading one request frame from a stream, within one deadline for the whole frame.
//!
//! What it does: reads the first three bytes, then the rest of a version 2 or 3 frame, and parses it.
//! What it does not do: it does not check a right and does not look at the name table.

use std::io;
use std::time::Duration;

use tokio::io::AsyncReadExt;
use tokio::time::timeout;

use super::frame::{
    parse_port_request, parse_site_request, request_tail_len, PortRequest, SiteRequest,
    MAX_SITE_NAME_BYTES, PORT_FRAME_VERSION_SITE,
};
use crate::transport::net::BoxRecv;

/// Deadline for the whole request frame, not for each read.
pub(super) const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);

/// A request of a port or of a site.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Request {
    Port(PortRequest),
    Site(SiteRequest),
}

/// The request of the stream; `None` if it is cut, late, or does not parse.
pub(super) async fn read_request(recv: &mut BoxRecv) -> Option<Request> {
    timeout(REQUEST_TIMEOUT, read_frame(recv))
        .await
        .ok()?
        .ok()?
}

async fn read_frame(recv: &mut BoxRecv) -> io::Result<Option<Request>> {
    let mut head = [0u8; 3];
    recv.read_exact(&mut head).await?;
    if head[0] == PORT_FRAME_VERSION_SITE {
        return read_site(recv, head).await;
    }
    let mut tail = [0u8; 1];
    let n = request_tail_len(&head);
    recv.read_exact(&mut tail[..n]).await?;
    let frame = [&head[..], &tail[..n]].concat();
    Ok(parse_port_request(&frame).ok().map(Request::Port))
}

/// The name length comes first; a length that cannot be right ends the read without waiting for bytes.
async fn read_site(recv: &mut BoxRecv, head: [u8; 3]) -> io::Result<Option<Request>> {
    let mut len = [0u8; 1];
    recv.read_exact(&mut len).await?;
    if !(1..=MAX_SITE_NAME_BYTES).contains(&usize::from(len[0])) {
        return Ok(None);
    }
    let mut name = vec![0u8; usize::from(len[0])];
    recv.read_exact(&mut name).await?;
    let frame = [&head[..], &len[..], &name].concat();
    Ok(parse_site_request(&frame).ok().map(Request::Site))
}

#[cfg(test)]
#[path = "request_read_tests.rs"]
mod tests;
