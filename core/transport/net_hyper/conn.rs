//! A `hyper` session: a control stream plus data streams, each one a separate DHT connection.
//! `establish_dialed_session` and `establish_accepted_session` run the header and `Ack` exchange, `HyperConn` implements `PeerConn`.
//! The table entry is made before `Open` on the dialing side and before `Ack` on the accepting side: a stream that arrives right
//! after the reply must find the session.
//!
//! Other modules:
//! - `close_log` — one close log line per session, from the side that closed first
//! - `ctrl` — control stream loops: read frames with a silence check, write with pings
//! - `establish` — session setup: table entry, header and `Ack` exchange, control loops
//! - `idle` — idle state of one session: its mode
//! - `read_limit` — the silence deadline of each control stream read
//! - `hs` — header and reply exchange on the control and data streams

mod close_log;
mod ctrl;
mod establish;
mod hs;
mod idle;
mod read_limit;

use hs::{expect_ack, send_header};

pub use establish::{establish_accepted_session, establish_dialed_session};

use crate::transport::net::closed::wait_until_closed;
use crate::transport::net::error::{NetError, NetResult};
use crate::transport::net::id::PeerId;
use crate::transport::net::idle::IdleWatch;
use crate::transport::net::link::{LinkInfo, PathKind};
use crate::transport::net::stream::{BoxFuture, StreamPair};
use crate::transport::net::transport::{PathWatch, PeerConn};
use crate::transport::net_hyper::link::{link_info, path_text_of, LinkMeter, Metered, PathFacts};
use crate::transport::net_hyper::path_watch::RelayPathWatch;
use crate::transport::net_hyper::table::{SessionKey, Sessions};
use crate::transport::net_hyper::wire::Ctrl;
use crate::transport::net_hyper::wire::REASON_MAX_BYTES;
use crate::transport::net_hyper::wire::{Header, Owner};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tokio::sync::{mpsc, watch};
use townjump_dht::Duplex;

/// How often the control stream sends `Ping`.
pub const PING_EVERY: Duration = Duration::from_secs(5);
/// How long the control stream may stay silent before the session is considered dead.
pub const DEAD_AFTER: Duration = Duration::from_secs(20);
/// Close code used when the other side went silent.
pub const CODE_SILENT: u32 = 0xFFFF_0002;
/// How many accepted streams not yet picked up by `accept()` the session holds.
const STREAM_QUEUE: usize = 256;

/// Dials a data stream to the other side: a DHT connection whose key has already been checked against `to`.
pub trait StreamDialer: Send + Sync {
    fn dial(&self, to: PeerId) -> BoxFuture<'_, NetResult<Box<dyn Duplex>>>;
}

/// Shared session state: held by the control stream loops and the handle.
pub(crate) struct HyperSessionState {
    peer: PeerId,
    session: u64,
    numbered_by_us: bool,
    dialer: Arc<dyn StreamDialer>,
    table: Arc<Sessions>,
    meter: Arc<LinkMeter>,
    out: mpsc::UnboundedSender<Ctrl>,
    /// A `Pong` is in `out` and the write loop did not take it yet.
    pong_queued: AtomicBool,
    close: OnceLock<(u32, Vec<u8>)>,
    closed_tx: watch::Sender<bool>,
    idle: idle::SessionIdle,
}

impl HyperSessionState {
    fn key(&self) -> SessionKey {
        SessionKey {
            peer: self.peer,
            session: self.session,
            numbered_by_us: self.numbered_by_us,
        }
    }

    fn subscribe(&self) -> watch::Receiver<bool> {
        self.closed_tx.subscribe()
    }

    fn send(&self, frame: Ctrl) -> bool {
        self.out.send(frame).is_ok()
    }

    /// The other side said whether it is idle.
    fn set_peer_idle(&self, on: bool) {
        self.idle.set_peer_idle(on);
        self.table.set_peer_idle(self.key(), on);
        // A close from another task can run between the two lines above. The limit must not stay.
        if self.is_closed() {
            self.table.set_peer_idle(self.key(), false);
        }
    }

    fn announce(&self) {
        self.meter.close();
        self.table.remove(self.key());
        self.closed_tx.send_replace(true);
    }

    /// Closes the session from our side and sends `Close`.
    pub(super) fn close_local(&self, code: u32, reason: &[u8]) {
        let reason = reason[..reason.len().min(REASON_MAX_BYTES)].to_vec();
        if self.close.set((code, reason.clone())).is_ok() {
            close_log::say_close(&self.peer, self.session, close_log::Side::Us, code, &reason);
            self.send(Ctrl::Close { code, reason });
            self.announce();
        }
    }

    /// Closes the session on a frame or on the other side dropping.
    pub(super) fn close_remote(&self, code: u32, reason: &[u8]) {
        if self.close.set((code, reason.to_vec())).is_ok() {
            close_log::say_close(
                &self.peer,
                self.session,
                close_log::Side::Peer,
                code,
                reason,
            );
            self.announce();
        }
    }

    fn is_closed(&self) -> bool {
        self.close.get().is_some()
    }

    fn owner(&self) -> Owner {
        match self.numbered_by_us {
            true => Owner::Dialer,
            false => Owner::Acceptor,
        }
    }

    async fn open_stream(&self) -> NetResult<StreamPair> {
        let mut stream = self.dialer.dial(self.peer).await?;
        send_header(
            &mut stream,
            &Header::Stream {
                session: self.session,
                owner: self.owner(),
            },
        )
        .await?;
        expect_ack(&mut stream).await?;
        Ok(self.metered(stream))
    }

    fn metered(&self, stream: Box<dyn Duplex>) -> StreamPair {
        let (r, w) = tokio::io::split(stream);
        self.meter_pair(StreamPair {
            send: Box::new(w),
            recv: Box::new(r),
        })
    }

    /// Wraps both halves of the stream with the session counter (for accepted streams too).
    fn meter_pair(&self, pair: StreamPair) -> StreamPair {
        StreamPair {
            send: Box::new(Metered::new(pair.send, self.meter.clone())),
            recv: Box::new(Metered::new(pair.recv, self.meter.clone())),
        }
    }
}

/// Session handle; the last dropped handle closes it with code 0.
pub struct HyperConn {
    core: Arc<HyperSessionState>,
    accept_rx: tokio::sync::Mutex<mpsc::Receiver<StreamPair>>,
}

impl Drop for HyperConn {
    fn drop(&mut self) {
        self.core.close_local(0, b"");
    }
}

impl HyperConn {
    /// Whether the session can use the table mark of its peer.
    #[cfg(test)]
    pub(crate) fn idle_confirmed(&self) -> bool {
        self.core.idle.confirmed()
    }

    /// Records the path facts of the session (the first call wins).
    pub(crate) fn note_path(&self, facts: PathFacts) {
        close_log::say_control_stream(&self.core.peer, self.core.session, facts.stream_id);
        self.core.meter.note_path(facts);
    }

    async fn open_inner(&self) -> NetResult<StreamPair> {
        let mut closed = self.core.subscribe();
        tokio::select! {
            biased;
            _ = wait_until_closed(&mut closed) => Err(NetError::Closed),
            res = self.core.open_stream() => res,
        }
    }

    async fn accept_inner(&self) -> NetResult<StreamPair> {
        let mut closed = self.core.subscribe();
        let mut rx = self.accept_rx.lock().await;
        tokio::select! {
            biased;
            _ = wait_until_closed(&mut closed) => Err(NetError::Closed),
            pair = rx.recv() => pair.map(|p| self.core.meter_pair(p)).ok_or(NetError::Closed),
        }
    }
}

impl PeerConn for HyperConn {
    fn peer(&self) -> PeerId {
        self.core.peer
    }

    fn stable_id(&self) -> u64 {
        self.core.session
    }

    fn open(&self) -> BoxFuture<'_, NetResult<StreamPair>> {
        Box::pin(self.open_inner())
    }

    fn accept(&self) -> BoxFuture<'_, NetResult<StreamPair>> {
        Box::pin(self.accept_inner())
    }

    fn link(&self) -> LinkInfo {
        link_info(&self.core.meter)
    }

    fn close(&self, code: u32, reason: &[u8]) {
        self.core.close_local(code, reason);
    }

    fn closed(&self) -> BoxFuture<'_, ()> {
        let mut rx = self.core.subscribe();
        Box::pin(async move { wait_until_closed(&mut rx).await })
    }

    fn is_closed(&self) -> bool {
        self.core.is_closed()
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn set_idle_aware(&self, aware: bool) {
        // The table first: the confirmed session must read the new mark.
        self.core.table.set_idle_aware(self.core.peer, aware);
        self.core.idle.confirm();
    }

    fn set_sleeper(&self, sleeper: bool) {
        // No confirmation: no frame goes out because of this mark.
        self.core.table.set_sleeper(self.core.peer, sleeper);
    }

    fn idle_watch(&self) -> IdleWatch {
        self.core.idle.watch()
    }

    fn path_watch(&self) -> Box<dyn PathWatch> {
        Box::new(RelayPathWatch::new(self.core.meter.relay_path()))
    }

    fn path_text(&self) -> String {
        let info = link_info(&self.core.meter);
        let relay = match info.path {
            PathKind::Relayed(r) => Some(r),
            _ => None,
        };
        path_text_of(info.rtt, relay)
    }

    fn path_lines(&self) -> Vec<String> {
        vec![self.path_text()]
    }

    fn close_reason(&self) -> String {
        let text = |(code, reason): &(u32, Vec<u8>)| {
            format!("code {code}: {}", String::from_utf8_lossy(reason))
        };
        self.core.close.get().map(text).unwrap_or_default()
    }
}

#[cfg(test)]
#[path = "conn_tests.rs"]
mod tests;
