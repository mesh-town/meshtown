//! Handler of incoming connections of `meshtown/log/1`.
//!
//! What it does: for each stream reads the request, checks the member, takes the one place and copies the report.
//! A change of the list or of the members cuts a transfer that lost its right.

use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::time::timeout;

use crate::exit::KeyedLineRate;
use crate::members::membership::Members;
use crate::node::output::say;
use crate::ports_sharing::withdraw::{until_withdrawn, Changes};
use crate::transport::net::{BoxFuture, BoxRecv, BoxSend, PeerConn, PeerId, ServiceHandler};

use super::access::LogReaders;
use super::frame::{self, encode_reply};
use super::source::ReportSource;

const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);
/// A reader that takes no bytes for this long loses the place.
const WRITE_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Clone)]
struct LogServer {
    members: Members,
    readers: LogReaders,
    source: ReportSource,
    /// Pacing of the refusal lines per member.
    lines: Arc<KeyedLineRate<PeerId>>,
}

pub(crate) fn log_service(
    members: Members,
    readers: LogReaders,
    source: ReportSource,
) -> Arc<dyn ServiceHandler> {
    Arc::new(LogServer {
        members,
        readers,
        source,
        lines: Arc::default(),
    })
}

impl ServiceHandler for LogServer {
    fn handle(&self, conn: Arc<dyn PeerConn>) -> BoxFuture<'static, ()> {
        Box::pin(serve_conn(self.clone(), conn))
    }
}

async fn serve_conn(server: LogServer, conn: Arc<dyn PeerConn>) {
    let peer = conn.peer();
    while let Ok(pair) = conn.accept().await {
        let server = server.clone();
        crate::node::output::spawn(serve_stream(server, peer, pair.send, pair.recv));
    }
}

async fn serve_stream(server: LogServer, peer: PeerId, mut send: BoxSend, mut recv: BoxRecv) {
    if !is_request(&mut recv).await {
        return server
            .refuse(&mut send, peer, frame::CODE_BAD_REQUEST)
            .await;
    }
    // Subscribe before the checks: a change after them is then never lost.
    let (own, value) = server.readers.watch();
    let mut changes = Changes::of(own, server.members.access().changes());
    let chosen = value.is_some_and(|a| a.includes(&peer));
    if !server.members.is_member(peer) || !chosen {
        return server.refuse(&mut send, peer, frame::CODE_REFUSED).await;
    }
    let Some(_place) = server.source.take_place() else {
        return server.refuse(&mut send, peer, frame::CODE_BUSY).await;
    };
    // `allows` and not `is_member`: a short loss of the link does not cut.
    let still_open = || server.members.access().allows(peer) && server.readers.allows(&peer);
    let work = server.transfer(&mut send, peer);
    if until_withdrawn(&mut changes, still_open, work)
        .await
        .is_none()
    {
        server.say(peer, "log access closed");
    }
}

/// Reads the request: the one byte of the version, in time.
async fn is_request(recv: &mut BoxRecv) -> bool {
    matches!(
        timeout(REQUEST_TIMEOUT, recv.read_u8()).await,
        Ok(Ok(frame::VERSION))
    )
}

/// `false` when the reader is gone or takes no bytes.
async fn write(send: &mut BoxSend, bytes: &[u8]) -> bool {
    matches!(
        timeout(WRITE_TIMEOUT, send.write_all(bytes)).await,
        Ok(Ok(()))
    )
}

impl LogServer {
    fn say(&self, peer: PeerId, what: &str) {
        say("log", format!("{}: {what}", self.members.peer_label(peer)));
    }

    async fn refuse(&self, send: &mut BoxSend, peer: PeerId, code: u8) {
        if let Some(held) = self.lines.due(peer, Instant::now()) {
            let more = match held {
                0 => String::new(),
                n => format!(" ({n} more not shown)"),
            };
            self.say(peer, &format!("log not given, code {code}{more}"));
        }
        if write(send, &encode_reply(code)).await {
            let _ = timeout(WRITE_TIMEOUT, send.shutdown()).await;
        }
    }

    async fn transfer(&self, send: &mut BoxSend, peer: PeerId) {
        let Some(mut parts) = self.source.report().await else {
            return self.refuse(send, peer, frame::CODE_NO_LOG).await;
        };
        self.say(peer, "reads the log of this device");
        let mut open = write(send, &encode_reply(frame::CODE_OK)).await;
        while open {
            let Some(part) = parts.recv().await else {
                break;
            };
            open = write(send, part.as_bytes()).await;
        }
        let sent = open && matches!(timeout(WRITE_TIMEOUT, send.shutdown()).await, Ok(Ok(())));
        let what = if sent {
            "log sent"
        } else {
            "log transfer stopped"
        };
        self.say(peer, what);
    }
}

#[cfg(test)]
#[path = "server_tests.rs"]
mod tests;
