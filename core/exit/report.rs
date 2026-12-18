//! `[exit]` (on the exit) and `[exit-client]` (on the client) lines: every 5 s on an exit service connection, only if
//! STREAM frames were sent or bytes were received during the period — UDP bytes grow even when idle (keep-alive, ACK),
//! STREAM frames and received stream bytes don't.
//!
//! What it does: watches the exit connection, prints the bytes sent and received during the period and
//! the congestion statistics of the selected path.
//! What it doesn't do: it doesn't parse what is inside the tunnel and doesn't sum across rotations.
//! Links: `ExitService::handle` spawns `log_link_stats_while_open` with the tag `exit` before the `accept` loop,
//! `PeerConnPool::open_peer_stream` with the tag `exit-client` when a new connection opens; the statistics are
//! `PeerConn::congestion_text` and `PeerConn::link`; a connection without counters gives `(0, 0)` and no lines.

use std::time::Duration;

use std::sync::Arc;

use crate::transport::net::{PeerConn, PeerId};
use tokio::time::sleep;

use crate::node::output::{say, short_peer_id};

const PERIOD: Duration = Duration::from_secs(5);

/// Counters of the connection at one moment, or their growth during a period.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Counts {
    sent: u64,
    received: u64,
    frames: u64,
}

/// A line for the period: without sent STREAM frames and received bytes (idle) there is no line.
fn exit_line(peer: &str, delta: Counts, path: &str, congestion: &str) -> Option<String> {
    if delta.frames == 0 && delta.received == 0 {
        return None;
    }
    let tail = if congestion.is_empty() {
        String::new()
    } else {
        format!("; {congestion}")
    };
    Some(format!(
        "{peer}: sent {} bytes, received {} bytes in 5 s; path: {path}{tail}",
        delta.sent, delta.received
    ))
}

fn counts(conn: &dyn PeerConn) -> Counts {
    let l = conn.link();
    Counts {
        sent: l.sent_bytes,
        received: l.recv_bytes,
        frames: l.stream_frames,
    }
}

/// Prints a line with the tag `tag` once per `PERIOD` while the connection is alive.
pub(super) async fn log_link_stats_while_open(
    conn: Arc<dyn PeerConn>,
    peer: PeerId,
    tag: &'static str,
) {
    let peer_text = short_peer_id(&peer);
    let mut prev = counts(&*conn);
    loop {
        sleep(PERIOD).await;
        if conn.is_closed() {
            break;
        }
        if let Some(line) = link_stats_line(&*conn, &peer_text, &mut prev) {
            say(tag, line);
        }
    }
}

/// Counter growth since the previous snapshot, per counter; a counter that went back counts as zero.
fn grown_since(prev: Counts, now: Counts) -> Counts {
    Counts {
        sent: now.sent.saturating_sub(prev.sent),
        received: now.received.saturating_sub(prev.received),
        frames: now.frames.saturating_sub(prev.frames),
    }
}

/// Takes a snapshot, moves `prev` to it and returns the period line, if there was traffic.
fn link_stats_line(conn: &dyn PeerConn, peer_text: &str, prev: &mut Counts) -> Option<String> {
    let now = counts(conn);
    let delta = grown_since(*prev, now);
    *prev = now;
    let (path, congestion) = (conn.path_text(), conn.congestion_text());
    exit_line(peer_text, delta, &path, &congestion)
}

#[cfg(test)]
#[path = "report_tests.rs"]
mod tests;
