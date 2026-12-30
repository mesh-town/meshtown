//! The `hyper` transport: a townjump DHT node, a server with an announcement, and dialing by key.
//! One node both listens and dials. The session is built by `conn`, incoming ones are parsed by `accept`.
//!
//! Other modules:
//! - `bind` — starts the transport: DHT node, server, gate, background tasks
//! - `dial_stages` — what a phase of a dial reached: whether the member answered, and how fast the punch can be
//! - `dialer` — dials DHT connections and checks the other side's key
//! - `factory` — DHT factory of the node: bootstrap list and saved table
//! - `gate_restart` — restarts an in-flight dial attempt when the dial gate changes
//! - `held` — A stream that holds a dial queue slot until the first reply arrives
//! - `hints` — direct-dial addresses of peers: invite hints, cache, last working address
//! - `listen` — server announcement, retried while the network changes and after a failure
//! - `listen_wait` — waiting for the outcome of the announcement
//! - `own_addr` — the address this node gives out for direct dials
//! - `phases` — two-phase dial: direct first; through a relay as well after a short delay or a handover
//! - `punch_book` — which peers may get a hole punch now, when the dial also has a relay
//! - `race` — race of dial attempts: first success wins
//! - `relay` — relay side: candidate source, dial memory, own relay node
//! - `slots` — dial slots: how many dials run at once

use crate::transport::net::addr::{PeerAddr, RelayRef};
use crate::transport::net::error::{NetError, NetResult};
use crate::transport::net::id::PeerId;
use crate::transport::net::link::NetInfo;
use crate::transport::net::service::ServiceId;
use crate::transport::net::stream::BoxFuture;
use crate::transport::net::transport::{PeerConn, Transport};
use crate::transport::net_hyper::accept::{AcceptCtx, Accepted};
use crate::transport::net_hyper::conn::establish_dialed_session;
use crate::transport::net_hyper::dht_table::TableSaver;
use crate::transport::net_hyper::gate::{Admit, PeerGate};
use crate::transport::net_hyper::link::{net_info, PathFacts};
use crate::transport::net_hyper::netchange::{spawn as spawn_netchange, DhtReact};
use crate::transport::net_hyper::records::HyperRecords;
use crate::transport::net_hyper::relay::RelayHost;
use crate::transport::net_hyperdht::RecordStore;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::{mpsc, watch};
use tokio::time::timeout;
use townjump_dht::{Dht, DhtError, DhtServer, Duplex, KeyPair};
use townjump_dht_peeroxide::{PeeroxideDht, PeeroxideFactory, PeeroxideServer};

mod bind;
mod dial_stages;
mod dialer;
pub(crate) mod factory;
mod gate_restart;
mod held;
mod hints;
mod listen;
mod listen_wait;
mod own_addr;
mod phases;
pub(super) mod punch_book;
mod race;
mod relay;
mod slots;

#[cfg(test)]
mod close_tests;
#[cfg(test)]
mod connect_opts_tests;
#[cfg(test)]
mod direct_fallback_tests;
#[cfg(test)]
mod direct_tests;
#[cfg(test)]
mod gate_restart_tests;
#[cfg(test)]
mod path_tests;
#[cfg(test)]
mod relay_api_tests;
#[cfg(test)]
mod relay_handover_tests;
#[cfg(test)]
mod relayed_dial_tests;
#[cfg(test)]
mod restart_tests;
#[cfg(test)]
mod slots_dial_tests;
#[cfg(test)]
mod test_phases;

use dialer::NodeDialer;
use gate_restart::{held_too_long, restart_on_gate_change};
#[cfg(test)]
pub(crate) use relay::DialFaults;
use slots::SLOT_WAIT;

/// Transport name in the config and in the registry.
pub const KIND: &str = "hyper";
/// Normal limit of the only phase of a dial without a relay, and of the wait for the dial gate.
const CONNECT_LIMIT: Duration = Duration::from_secs(10);
/// How long the direct phase of a dial with a relay candidate may take.
const DIRECT_LIMIT: Duration = Duration::from_secs(5);
/// How long the direct phase runs alone at most. Then the relay phase starts beside it.
const RELAY_DELAY: Duration = Duration::from_secs(2);
/// How long the relay phase may take. A phase that starts early also gets the time until `DIRECT_LIMIT`, so a
/// dial with a normal punch never gets less time.
const RELAY_LIMIT: Duration = Duration::from_secs(8);
/// How long the last phase of a dial may take when the punch is slow, counted from the start of the phase. An
/// early start does not make it longer: the punch book pauses a member whose place is held longer than this.
const SLOW_PUNCH_LIMIT: Duration = Duration::from_secs(20);
/// Limit of one `connect` without a relay source: the wait for a dial slot, then 22 s for the slow phase and
/// the `Ack`.
const SOLO_CONNECT_LIMIT: Duration = SLOT_WAIT.saturating_add(Duration::from_secs(22));
/// Limit of one `connect` that may take both phases: the wait for a dial slot, then 27 s for the two phases, the
/// second one slow, and the `Ack`.
const RELAYED_CONNECT_LIMIT: Duration = SLOT_WAIT.saturating_add(Duration::from_secs(27));
/// How many incoming sessions wait for `accept`.
const ACCEPT_QUEUE: usize = 64;

/// Node parameters: `None` — addresses from `TOWNJUMP_BOOTSTRAP` or the public townjump nodes.
#[derive(Clone, Debug)]
pub struct HyperOpts {
    pub bootstrap: Option<Vec<String>>,
    /// Watch the OS network and survive its change (disabled in tests).
    pub watch_net: bool,
    /// File of the saved DHT table: read before the node starts, written while it runs and on close; `None` — off.
    pub table_file: Option<PathBuf>,
    /// Receive side of the stream limits: the window cap and the memory budget.
    pub recv_window: crate::node::machine_memory::RecvWindow,
}

/// The automatic rule by an unknown RAM is the value for a short-lived transport brought up without process settings.
impl Default for HyperOpts {
    fn default() -> Self {
        HyperOpts {
            bootstrap: None,
            watch_net: false,
            table_file: None,
            recv_window: crate::node::machine_memory::recv_window(0, 0, None),
        }
    }
}

type ListenOutcome = Option<Result<(), String>>;

pub struct HyperTransport {
    me: PeerId,
    node: Arc<PeeroxideDht>,
    server: PeeroxideServer,
    gate: Arc<PeerGate>,
    ctx: Arc<AcceptCtx>,
    dialer: Arc<NodeDialer>,
    incoming: tokio::sync::Mutex<mpsc::Receiver<Accepted>>,
    listen_outcome: watch::Sender<ListenOutcome>,
    closed: watch::Sender<bool>,
    close_started: AtomicBool,
    saver: Option<TableSaver>,
    relay_host: Mutex<Option<RelayHost>>,
    relay_factory: PeeroxideFactory,
    relay_identity: KeyPair,
}

/// The limit of one `connect`, the wait for a dial slot included. The relay phase needs more time, so the longer
/// limit applies only when a source is set.
pub(crate) fn connect_limit(has_source: bool) -> Duration {
    match has_source {
        true => RELAYED_CONNECT_LIMIT,
        false => SOLO_CONNECT_LIMIT,
    }
}

pub fn dht_error_to_net_error(e: DhtError) -> NetError {
    match e {
        DhtError::PeerNotFound => NetError::NoRoute,
        DhtError::Destroyed => NetError::Closed,
        DhtError::Io(io) => NetError::Io(io),
        other => NetError::Other(anyhow::anyhow!("{other}")),
    }
}

fn new_session() -> NetResult<u64> {
    let mut bytes = [0u8; 8];
    crate::members::network_key::fill_random(&mut bytes).map_err(NetError::Other)?;
    Ok(u64::from_be_bytes(bytes))
}

impl HyperTransport {
    async fn watch_network(&self) {
        spawn_netchange(Arc::new(self.react()), self.closed.subscribe()).await
    }

    fn react(&self) -> DhtReact {
        let punch = self.dialer.punch.clone();
        DhtReact::new(self.node.clone(), self.ctx.clone(), punch)
    }

    /// Port of the DHT socket, the one a peer's `connect_direct` targets.
    pub async fn local_port(&self) -> Option<u16> {
        self.node.local_port().await.ok()
    }

    /// `Some(predicate)` — admit to services by it; `None` — everyone.
    pub fn set_admit(&self, admit: Option<Admit>) {
        self.gate.set_admit(admit);
    }

    /// Record store of the DHT on the same node that listens and dials.
    pub fn records(&self) -> Arc<dyn RecordStore> {
        Arc::new(HyperRecords {
            node: self.node.clone(),
        })
    }

    /// Refuses a dial after `close`, to ourselves; otherwise waits for dials to open and notes the hints.
    /// The wait has no limit here: `connect` ends a dial whose gate stays closed.
    async fn check_dial_allowed(&self, to: &PeerAddr) -> NetResult<()> {
        if self.close_started.load(Ordering::SeqCst) {
            return Err(NetError::Closed);
        }
        self.ctx.dials_open().await;
        if to.id == self.me {
            return Err(NetError::NoRoute);
        }
        self.add_hints(to);
        Ok(())
    }

    async fn connect_inner(&self, to: PeerAddr, svc: ServiceId) -> NetResult<Arc<dyn PeerConn>> {
        self.check_dial_allowed(&to).await?;
        let gate = self.ctx.dials_gate();
        let (ctrl, facts) =
            restart_on_gate_change(gate, || self.dialer.dial_with_path(to.id)).await?;
        self.start_dialed_session(to.id, svc, ctrl, facts).await
    }

    async fn start_dialed_session(
        &self,
        to: PeerId,
        svc: ServiceId,
        ctrl: Box<dyn Duplex>,
        facts: PathFacts,
    ) -> NetResult<Arc<dyn PeerConn>> {
        let session = new_session()?;
        let stream_dialer = self.dialer.clone();
        let conn = establish_dialed_session(
            to,
            session,
            svc.as_bytes(),
            ctrl,
            stream_dialer,
            self.ctx.sessions.clone(),
        )
        .await?;
        conn.note_path(facts);
        self.ctx.track(&conn);
        Ok(conn)
    }

    #[cfg(test)]
    pub(crate) fn net_react(&self) -> DhtReact {
        self.react()
    }

    #[cfg(test)]
    pub(crate) fn punch_book(&self) -> Arc<punch_book::PunchBook> {
        self.dialer.punch.clone()
    }

    /// Models `kill -9`: the DHT node stops, with no close frames and no withdrawn announcement.
    /// Peers see only silence.
    #[cfg(test)]
    pub(crate) async fn crash(&self) {
        let _ = self.node.destroy().await;
    }

    async fn accept_inner(&self) -> Option<Accepted> {
        let mut closed = self.closed.subscribe();
        let mut rx = self.incoming.lock().await;
        tokio::select! {
            biased;
            _ = closed.wait_for(|c| *c) => None,
            item = rx.recv() => item,
        }
    }

    // The relay host stops in parallel with the server, so the slower of the two sets the close time.
    async fn close_inner(&self) {
        if self.close_started.swap(true, Ordering::SeqCst) {
            return;
        }
        self.ctx.close_sessions(0, b"transport closed");
        let host = self.host_slot().take();
        let stop_host = async {
            if let Some(host) = host {
                host.close().await;
            }
        };
        // The server withdraws its announcement before the DHT node is destroyed.
        let stop_server = async {
            let _ = self.server.close().await;
            if let Some(saver) = &self.saver {
                saver.finish().await;
            }
            let _ = self.node.destroy().await;
        };
        tokio::join!(stop_host, stop_server);
        self.closed.send_replace(true);
    }
}

impl Transport for HyperTransport {
    fn kind(&self) -> &'static str {
        KIND
    }

    fn me(&self) -> PeerId {
        self.me
    }

    fn local_addr(&self) -> PeerAddr {
        PeerAddr {
            id: self.me,
            hints: own_addr::own_hints(&self.node.node_mode()),
        }
    }

    fn can_reach(&self, _to: &PeerAddr) -> bool {
        true
    }

    fn add_hints(&self, addr: &PeerAddr) {
        if addr.id != self.me {
            self.dialer.hints.note(addr);
        }
    }

    fn proven_addr(&self, peer: PeerId) -> Option<SocketAddr> {
        self.dialer.hints.proven(peer).map(SocketAddr::V4)
    }

    fn set_relays(&self, _relays: &[RelayRef]) {}

    fn serve(&self, svcs: &[ServiceId]) {
        self.ctx.serve(svcs);
    }

    fn connect(
        &self,
        to: &PeerAddr,
        svc: ServiceId,
    ) -> BoxFuture<'_, NetResult<Arc<dyn PeerConn>>> {
        let to = to.clone();
        Box::pin(async move {
            let dial = timeout(
                connect_limit(self.dialer.relay.has_source()),
                self.connect_inner(to, svc),
            );
            // A closed gate is not a slow punch: it does not get the long limit.
            tokio::select! {
                out = dial => out.map_err(|_| NetError::Timeout)?,
                () = held_too_long(self.ctx.dials_gate(), CONNECT_LIMIT) => Err(NetError::Timeout),
            }
        })
    }

    fn accept(&self) -> BoxFuture<'_, Option<Accepted>> {
        Box::pin(self.accept_inner())
    }

    fn net_info(&self) -> NetInfo {
        let seen = self.listen_outcome.borrow().as_ref().map(|res| res.is_ok());
        net_info(seen)
    }

    fn close(&self) -> BoxFuture<'_, ()> {
        Box::pin(self.close_inner())
    }
}
