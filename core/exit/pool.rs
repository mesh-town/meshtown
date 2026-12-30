//! Connections to network members: one per member (`PeerConnPool`, the service is set at creation), a stream
//! per request (`ask_exit_to_connect` — only for the exit pool).

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use super::load::Answer;
use super::pool_busy::PoolBusy;
use crate::transport::net::{BoxRecv, BoxSend, NetStack, PeerConn, PeerId, ServiceId, StreamPair};
use anyhow::{anyhow, bail, Result};
use tokio::sync::Mutex as AsyncMutex;
use tokio::time::timeout;

use crate::node::output::short_peer_id;

use super::ask_reply::read_exit_reply;
use super::frame::encode_exit_request;
use super::gateway_memo::GatewayMemo;
use super::pool_dial::{Dial, DialCell};
use super::traffic::ExitTraffic;

/// How long to wait for `open_bi` (the connection's stream budget is exhausted) before refusing the request.
pub const OPEN_STREAM_TIMEOUT: Duration = Duration::from_secs(10);

/// Limit of one dial of the pool, counted from its start; the requests that wait for it get its error.
/// It is longer than the limit of `connect` of any transport, the wait for a dial slot included, so the
/// transport ends a dial itself and marks a dead relay.
pub const CONNECT_WAIT: Duration = Duration::from_secs(45);

/// The `open_bi` deadline passed: the connection is alive, but all exit streams are busy. It is carried inside
/// `anyhow::Error`; the caller finds it via `downcast_ref` and tells "exit overloaded"
/// from "exit is not responding". The exit's own short reply (`ExitBusy`) is the second such sign.
#[derive(Debug)]
pub struct StreamBusy {
    /// Short exit id.
    pub peer: String,
    /// How many seconds `open_bi` was awaited.
    pub secs: u64,
    pub open_bi_waiter_count: usize,
}

impl std::fmt::Display for StreamBusy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "stream to {} didn't open in {} s — waiting for a stream: {}",
            self.peer, self.secs, self.open_bi_waiter_count
        )
    }
}

impl std::error::Error for StreamBusy {}

/// Connections to members: one per member, a stream per request.
/// Dials connections through the service set at creation. The map lock is held only to pick
/// the member's cell — a handshake with an unreachable member doesn't delay streams to the others.
#[derive(Clone)]
pub struct PeerConnPool {
    conns: Arc<AsyncMutex<HashMap<PeerId, DialCell>>>,
    svc: ServiceId,
    /// How many pool tasks (of all clones) are currently waiting on `open_bi`.
    open_bi_waiter_count: Arc<AtomicUsize>,
    /// Deadline for one stream's `open_bi`; when it expires `open_peer_stream` returns an error.
    open_timeout: Duration,
    /// Limit of one dial; when it expires the dial ends with an error.
    connect_wait: Duration,
    /// Speed registry: the pool's outgoing connections are counted as `ThroughPeer`; `None` — not counted.
    traffic: Option<ExitTraffic>,
    /// Exits that refused the UDP gateway target.
    gateway: GatewayMemo,
    /// The client's "exit is busy" log lines and the count of refusals per exit.
    busy: PoolBusy,
    /// Shared UDP gateway streams to the exits.
    pub(in crate::exit) udpgw: super::udpgw::UdpgwMux,
}

/// Guard of the waiting counter: +1 on creation, −1 on `Drop` (success, error, deadline, dropped future).
struct OpenBiWaiterGuard(Arc<AtomicUsize>);

impl OpenBiWaiterGuard {
    fn enter(counter: &Arc<AtomicUsize>) -> OpenBiWaiterGuard {
        counter.fetch_add(1, Ordering::SeqCst);
        OpenBiWaiterGuard(counter.clone())
    }
}

impl Drop for OpenBiWaiterGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Default for PeerConnPool {
    /// The exit protocol pool.
    fn default() -> PeerConnPool {
        PeerConnPool::new(crate::transport::net::service::EXIT)
    }
}

impl PeerConnPool {
    /// An empty pool whose connections are dialed through the service `svc`.
    pub fn new(svc: ServiceId) -> PeerConnPool {
        PeerConnPool {
            conns: Arc::default(),
            svc,
            open_bi_waiter_count: Arc::default(),
            open_timeout: OPEN_STREAM_TIMEOUT,
            connect_wait: CONNECT_WAIT,
            traffic: None,
            gateway: GatewayMemo::default(),
            busy: PoolBusy::new(),
            udpgw: super::udpgw::UdpgwMux::default(),
        }
    }

    /// A new empty pool of the service `svc` that counts speed in the same registry as this one.
    pub fn for_service(&self, svc: ServiceId) -> PeerConnPool {
        let mut pool = PeerConnPool::new(svc);
        pool.traffic = self.traffic.clone();
        pool
    }

    /// `Some(busy replies held back since the last line)` when a "busy" log line is due, else `None`.
    pub(crate) fn busy_line_due(&self, now: std::time::Instant) -> Option<u64> {
        self.busy.line_due(now)
    }

    /// Notes that `peer` answered a request (`Replied`, any code) or said "busy" (`Busy`).
    pub(crate) fn note_answer(&self, peer: PeerId, answer: Answer, now: std::time::Instant) {
        self.busy.record(peer, answer, now);
    }

    /// `Some((refused, attempts))` of the last two minutes while `peer` refuses us, else `None`.
    pub(crate) fn exit_busy(&self, peer: PeerId, now: std::time::Instant) -> Option<(u64, u64)> {
        self.busy.refusing(peer, now)
    }

    /// Whether `peer` refused the UDP gateway target recently (then it is not asked again for a while).
    pub fn gateway_refused_recently(&self, peer: PeerId) -> bool {
        self.gateway
            .refused_recently(peer, std::time::Instant::now())
    }

    /// Notes that `peer` refused the UDP gateway target.
    pub fn note_gateway_refused(&self, peer: PeerId) {
        self.gateway
            .remember_refused(peer, std::time::Instant::now());
    }

    /// Turns on speed counting of the pool's outgoing connections in the `traffic` registry.
    pub fn with_traffic(mut self, traffic: ExitTraffic) -> PeerConnPool {
        self.traffic = Some(traffic);
        self
    }

    /// Replaces the `open_bi` deadline (tests; the node calls `PeerConnPool::default()`).
    pub fn with_open_timeout(mut self, limit: Duration) -> Self {
        self.open_timeout = limit;
        self
    }

    /// Replaces the dial limit (tests; the node calls `PeerConnPool::default()`).
    #[cfg(test)]
    pub fn with_connect_wait(mut self, limit: Duration) -> Self {
        self.connect_wait = limit;
        self
    }

    pub fn open_bi_waiter_count(&self) -> usize {
        self.open_bi_waiter_count.load(Ordering::SeqCst)
    }

    /// Opens a stream to a member through the pool's service; a closed connection is reopened.
    /// `open` waits no longer than `open_timeout` (default `OPEN_STREAM_TIMEOUT`), then returns an error.
    pub async fn open_peer_stream(&self, stack: &NetStack, peer: PeerId) -> Result<StreamPair> {
        let (_, pair) = self.open_stream(stack, peer).await?;
        Ok(pair)
    }

    /// Like `open_peer_stream`, plus the `stable_id` of the connection the stream is on (for `forget`).
    /// A failed `open` drops the connection from the cell: the next request dials a new one.
    async fn open_stream(&self, stack: &NetStack, peer: PeerId) -> Result<(u64, StreamPair)> {
        let conn = self.cell_connection(stack, peer).await?;
        let id = conn.stable_id();
        let _open_bi_waiter = OpenBiWaiterGuard::enter(&self.open_bi_waiter_count);
        let pair = self.open_bi_in_time(&conn, peer, id).await?;
        Ok((id, pair))
    }

    /// Opens a stream on `conn` within `open_timeout`. A failed `open` drops the connection `id` from the cell;
    /// an expired deadline is a `StreamBusy` error (the connection stays).
    async fn open_bi_in_time(
        &self,
        conn: &Arc<dyn PeerConn>,
        peer: PeerId,
        id: u64,
    ) -> Result<StreamPair> {
        match timeout(self.open_timeout, conn.open()).await {
            Ok(Ok(pair)) => Ok(pair),
            Ok(Err(e)) => {
                self.forget(peer, id).await;
                Err(anyhow!(
                    "stream to {} didn't open: {e}",
                    short_peer_id(&peer)
                ))
            }
            Err(_) => Err(StreamBusy {
                peer: short_peer_id(&peer),
                secs: self.open_timeout.as_secs(),
                open_bi_waiter_count: self.open_bi_waiter_count(),
            }
            .into()),
        }
    }

    /// The member's connection: waits for the dial of its cell.
    async fn cell_connection(&self, stack: &NetStack, peer: PeerId) -> Result<Arc<dyn PeerConn>> {
        self.slot(stack, peer).await.conn().await
    }

    /// `stable_id` of the connection held for `peer`, if any.
    #[cfg(test)]
    pub(crate) async fn cached_id(&self, peer: PeerId) -> Option<u64> {
        let map = self.conns.lock().await;
        map.get(&peer)?.id()
    }

    /// Removes the member's cell if it still holds the connection with this `stable_id`. The connection is
    /// not closed: other streams may live on it.
    pub(crate) async fn forget(&self, peer: PeerId, stable_id: u64) {
        let mut map = self.conns.lock().await;
        if map.get(&peer).and_then(DialCell::id) == Some(stable_id) {
            map.remove(&peer);
        }
    }

    /// The member's cell. A cell with a failed dial or a closed connection gets a new dial. The map lock is
    /// held only inside this function and never waits for the network.
    async fn slot(&self, stack: &NetStack, peer: PeerId) -> DialCell {
        let mut map = self.conns.lock().await;
        if let Some(cell) = map.get(&peer).filter(|cell| cell.is_usable()) {
            return cell.clone();
        }
        let dial = Dial {
            stack: stack.clone(),
            peer,
            svc: self.svc,
            traffic: self.traffic.clone(),
            wait: self.connect_wait,
        };
        let cell = DialCell::start(dial.connect());
        map.insert(peer, cell.clone());
        cell
    }
}

/// Overload line tag for a pool by service: the `[exit-client]` line exists only for the exit pool.
fn link_stats_tag(svc: ServiceId) -> Option<&'static str> {
    (svc == crate::transport::net::service::EXIT).then_some("exit-client")
}

/// Starts a watcher for a new connection if this service's pool has a line.
pub(super) fn spawn_link_stats_log(conn: Arc<dyn PeerConn>, peer: PeerId, svc: ServiceId) {
    if let Some(tag) = link_stats_tag(svc) {
        crate::node::output::spawn(super::report::log_link_stats_while_open(conn, peer, tag));
    }
}

/// Asks a member to open a connection (exit pool only); returns the stream and the reply code.
pub async fn ask_exit_to_connect(
    stack: &NetStack,
    pool: &PeerConnPool,
    peer: PeerId,
    target_host: &str,
    port: u16,
) -> Result<(BoxSend, BoxRecv, u8)> {
    use tokio::io::AsyncWriteExt;
    let (id, StreamPair { mut send, mut recv }) = pool.open_stream(stack, peer).await?;
    let frame = encode_exit_request(target_host, port)?;
    if let Err(e) = send.write_all(&frame).await {
        pool.forget(peer, id).await;
        bail!("request not sent: {e}");
    }
    let code = read_exit_reply(&mut recv, &peer).await?;
    Ok((send, recv, code))
}

#[cfg(test)]
#[path = "pool_ask_tests.rs"]
mod ask_tests;
#[cfg(test)]
#[path = "pool_reply_tests.rs"]
mod reply_tests;
#[cfg(test)]
#[path = "pool_tests.rs"]
mod tests;
#[cfg(test)]
#[path = "pool_wait_tests.rs"]
mod wait_tests;
