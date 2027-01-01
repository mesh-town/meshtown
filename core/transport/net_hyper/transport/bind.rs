//! Starting the transport: the DHT node, the server, the gate and the background tasks.

use super::factory::factory_for;
use super::hints::HintBook;
use super::listen::run_listen;
use super::relay::RelayDial;
use super::slots::DialSlots;
use super::{dht_error_to_net_error, HyperOpts, HyperTransport, NodeDialer, ACCEPT_QUEUE};
use crate::transport::net::beat_wait::BeatWait;
use crate::transport::net::error::NetResult;
use crate::transport::net::id::{NodeSecret, PeerId};
use crate::transport::net::idle;
use crate::transport::net::outside_addr::{self, OutsideAddr};
use crate::transport::net_hyper::accept::{accept_loop, AcceptCtx, Accepted};
use crate::transport::net_hyper::beat::follow_idle;
use crate::transport::net_hyper::dht_table::TableSaver;
use crate::transport::net_hyper::gate::PeerGate;
use crate::transport::net_hyper::idle_peers::SilenceLimits;
use crate::transport::net_hyper::keys::{key_pair, relay_key_pair};
use crate::transport::net_hyper::outside_watch::follow_outside;
use crate::transport::net_hyper::table::Sessions;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{mpsc, watch};
use townjump_dht::{Dht, DhtFactory, Incoming, KeyPair, ServerOpts};
use townjump_dht_peeroxide::{PeeroxideDht, PeeroxideFactory};

/// How long a node whose server could not be created may take to shut down.
const ABANDONED_NODE_CLOSE_WAIT: Duration = Duration::from_secs(6);

/// Shuts down a node that never got a server; gives up after `ABANDONED_NODE_CLOSE_WAIT`, the result is ignored.
async fn destroy_abandoned(node: &PeeroxideDht) {
    if tokio::time::timeout(ABANDONED_NODE_CLOSE_WAIT, node.destroy())
        .await
        .is_err()
    {
        tracing::debug!("shutting down the node that got no server took too long");
    }
}

/// The DHT factory for the node options.
fn dht_factory(opts: &HyperOpts) -> PeeroxideFactory {
    let table_file = opts.table_file.as_deref();
    factory_for(opts.bootstrap.clone(), table_file, opts.recv_window)
}

/// `reusable_socket`: same as townjump-server, so that clients follow the remembered route.
fn server_opts() -> ServerOpts {
    ServerOpts {
        firewall: None,
        reusable_socket: true,
        ..Default::default()
    }
}

/// The library keeps the limit per node: it also applies to the streams that open later.
impl SilenceLimits for PeeroxideDht {
    fn set_silence_limit(&self, peer: PeerId, limit: Option<Duration>) {
        PeeroxideDht::set_silence_limit(self, *peer.as_bytes(), limit);
    }

    fn set_quiet(&self, peer: PeerId, quiet: bool) {
        PeeroxideDht::set_quiet(self, *peer.as_bytes(), quiet);
    }
}

/// The shared state of accepting and dialing, with a new session table that sets the limits of the node.
fn accept_ctx(
    dialer: Arc<NodeDialer>,
    accepted_tx: mpsc::Sender<Accepted>,
    gate: Arc<PeerGate>,
) -> Arc<AcceptCtx> {
    let sessions = Arc::new(Sessions::with_limits(dialer.node.clone()));
    Arc::new(AcceptCtx::new(dialer, accepted_tx, gate, sessions))
}

impl HyperTransport {
    /// Starts the node and the server; `listen` runs as a task (wait for its outcome with `wait_listen_outcome`).
    pub async fn bind(secret: NodeSecret, opts: HyperOpts) -> NetResult<Arc<Self>> {
        let kp = key_pair(&secret);
        let factory = dht_factory(&opts);
        let relay_factory = factory.clone();
        let node = Arc::new(
            factory
                .create(Some(kp.clone()))
                .await
                .map_err(dht_error_to_net_error)?,
        );
        let gate = Arc::new(PeerGate::open());
        let (server, incoming) = match node.create_server(server_opts()) {
            Ok(created) => created,
            Err(e) => {
                destroy_abandoned(&node).await;
                return Err(dht_error_to_net_error(e));
            }
        };
        let saver = opts
            .table_file
            .map(|path| TableSaver::start(node.clone(), path));
        let (accepted_tx, out) = mpsc::channel(ACCEPT_QUEUE);
        let dialer = Arc::new(NodeDialer {
            node: node.clone(),
            slots: DialSlots::default(),
            hints: HintBook::default(),
            relay: RelayDial::default(),
            punch: Arc::default(),
        });
        let ctx = accept_ctx(dialer.clone(), accepted_tx, gate.clone());
        let this = Arc::new(Self {
            me: secret.peer_id(),
            node,
            server,
            gate,
            ctx,
            dialer,
            incoming: tokio::sync::Mutex::new(out),
            listen_outcome: watch::channel(None).0,
            closed: watch::channel(false).0,
            close_started: AtomicBool::new(false),
            saver,
            relay_host: std::sync::Mutex::new(None),
            relay_factory,
            relay_identity: relay_key_pair(&secret),
        });
        this.start_transport_tasks(incoming, kp, opts.watch_net)
            .await;
        Ok(this)
    }

    /// Starts the accept loop, the server announcement, the idle mode and, if asked, the network watcher with the
    /// watch of the outside address.
    async fn start_transport_tasks(
        self: &Arc<Self>,
        incoming: Incoming,
        kp: KeyPair,
        watch_net: bool,
    ) {
        crate::node::output::spawn(accept_loop(incoming, self.ctx.clone()));
        crate::node::output::spawn(run_listen(
            self.listen_outcome.clone(),
            self.server.clone(),
            kp,
            self.closed.subscribe(),
        ));
        crate::node::output::spawn(follow_idle(
            idle::process(),
            self.node.clone(),
            self.closed.subscribe(),
        ));
        if watch_net {
            self.watch_network().await;
            self.watch_outside_address(outside_addr::process());
        }
    }

    /// Asks the node for its outside address and writes it into `store` until `close`.
    fn watch_outside_address(&self, store: &'static OutsideAddr) {
        let node = self.node.clone();
        let read = move || {
            let node = node.clone();
            async move { node.outside_ip().await }
        };
        crate::node::output::spawn(follow_outside(
            read,
            store,
            BeatWait::process(),
            self.closed.subscribe(),
        ));
    }
}

#[cfg(test)]
#[path = "bind_tests.rs"]
mod tests;
