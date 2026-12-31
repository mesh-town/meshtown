//! The second start phase: sync, the network stack with service handlers, and the member/resolver contexts — everything
//! that ties the transports to the rest of the network. Discovery is built here too: the `invite`, `cache`
//! and `hyperdht` sources go into the stack, the `found` tap leads to the main loop.
//!
//! - `context` — the member and resolver contexts of a new node
//! - `known_authors` — the member list as the source of the authors that the replica knows

use portable_atomic::AtomicU64;
use std::collections::{HashMap, HashSet};
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicUsize};
use std::sync::{Arc, OnceLock};

use crate::proxy::route_country::ExitChoice;
use crate::transport::net::{
    NetChoice, NetError, NetStack, PeerAddr, Registry, SyncBackend, SyncCtx,
};
use anyhow::Result;
use tokio::sync::{mpsc, watch, Notify};

use crate::exit::{Clients, ExitTraffic};
use crate::member_log::access::LogReaders;
use crate::members::access::view::AccessView;
use crate::members::membership::{MemberContext, MemberEvent, Members};
use crate::members::peer_names::PeerNames;
use crate::node::output::say;
use crate::ports_sharing::{PublishedPortsTable, SitesTable};
use crate::proxy::domains::DomainList;
use crate::site_checks::reachability::CheckConfig;
use crate::transport::peers_cache::PeersCache;

use crate::node::config::NodeConfig;

use super::boot::Boot;
use super::preload::{load_sources, preload_peer_names_into_members};
use super::stack::{build_stack, Built};
use context::{build_member_context, build_resolver_context};
use known_authors::known_authors;

mod context;
mod known_authors;

/// What `spawn_network` hands to the main loop: discovery reports, member events and the address cache.
pub(super) struct Inbound {
    pub(super) found: mpsc::Receiver<PeerAddr>,
    pub(super) events: mpsc::UnboundedReceiver<MemberEvent>,
    pub(super) cache: PeersCache,
}

/// Sync (swarm and replicas), the network stack and the member/resolver contexts — everything that ties
/// the transports to the rest of the network.
pub(super) struct Net {
    pub(super) sync_backend: Arc<dyn SyncBackend>,
    pub(super) members: Members,
    pub(super) ok_probe_count: Arc<AtomicUsize>,
    pub(super) probe_interval_secs: Arc<AtomicU64>,
    /// The list of selected exits: one source for both `RouteCtx` and the volume probe.
    pub(super) route_exits: Arc<watch::Sender<ExitChoice>>,
    pub(super) ctx: MemberContext,
    pub(super) blocked_domains: Arc<HashSet<String>>,
    pub(super) check_cfg: CheckConfig,
    pub(super) resolver: Arc<crate::site_checks::doh::Resolver>,
    pub(super) exit_hosts: Arc<HashMap<String, SocketAddr>>,
    pub(super) exit_on: Arc<AtomicBool>,
    pub(super) exit_iface: crate::iface_bind::OutIface,
    pub(super) exit_internal: crate::exit::InternalNet,
    pub(super) exit_resolver: Arc<crate::site_checks::doh::Resolver>,
    pub(super) direct_iface: crate::iface_bind::OutIface,
    pub(super) exit_announce_wakeup: Arc<Notify>,
    pub(super) domain_list_cell: Arc<OnceLock<DomainList>>,
    pub(super) exit_clients: Clients,
    pub(super) exit_traffic: ExitTraffic,
    pub(super) stack: NetStack,
    /// The `found` tap: a clone sits in `RunningNode.introduce`; the receiver is in `Inbound`.
    pub(super) found_tx: mpsc::Sender<PeerAddr>,
    pub(super) ports: PublishedPortsTable,
    pub(super) sites: SitesTable,
    pub(super) log_readers: LogReaders,
    pub(super) peer_names: PeerNames,
}

/// Members, the volume probe and peer names: everything `wire_members` assembles before the stack.
pub(super) struct Wired {
    pub(super) members: Members,
    pub(super) ok_probe_count: Arc<AtomicUsize>,
    pub(super) probe_interval_secs: Arc<AtomicU64>,
    pub(super) ctx: MemberContext,
    pub(super) route_exits: Arc<watch::Sender<ExitChoice>>,
    pub(super) peer_names: PeerNames,
}

/// Pieces for receiving traffic needed by the stack and `Net`: the block list, checks, resolver, exits.
pub(super) struct ServeParts {
    pub(super) blocked_domains: Arc<HashSet<String>>,
    pub(super) check_cfg: CheckConfig,
    pub(super) resolver: Arc<crate::site_checks::doh::Resolver>,
    pub(super) exit_hosts: Arc<HashMap<String, SocketAddr>>,
    pub(super) ports: PublishedPortsTable,
    pub(super) sites: SitesTable,
    pub(super) log_readers: LogReaders,
    pub(super) exit_clients: Clients,
    pub(super) exit_traffic: ExitTraffic,
}

/// Brings up sync and the network stack; assembles the member and resolver contexts. The member event
/// channel, the discovery report receiver and the address cache are returned in `Inbound` — their consumer
/// (`run_node_loop`) appears later.
pub(super) async fn spawn_network(cfg: &NodeConfig, boot: &Boot) -> Result<(Net, Inbound)> {
    spawn_with(cfg, boot, sync_registry()).await
}

async fn spawn_with(cfg: &NodeConfig, boot: &Boot, syncs: Registry) -> Result<(Net, Inbound)> {
    // The sync services (`mesh` has two) go to `build_stack`, the weak stack handle comes after it.
    let sync_backend = open_sync_backend(cfg, boot, syncs).await?;
    let (wired, event_rx) = wire_members(cfg, boot);
    // The source is set before the stack serves the first session.
    let access = wired.members.access();
    sync_backend.attach_known_authors(known_authors(access, cfg.net_root));
    let (found_tx, found_rx) = mpsc::channel::<PeerAddr>(64);
    let (cache, sources) = load_sources(cfg, boot);
    let serve = serve_parts(cfg)?;
    let built = build_stack(
        cfg,
        boot,
        &wired,
        &serve,
        (sources, found_tx.clone()),
        sync_backend.services(),
    )?;
    wired.members.guard_services(&built.stack);
    sync_backend.attach_stack(built.stack.downgrade());
    let net = assemble_net(sync_backend, wired, serve, built, found_tx);
    Ok((
        net,
        Inbound {
            found: found_rx,
            events: event_rx,
            cache,
        },
    ))
}

/// Opens sync (swarm and replicas) and writes a line about a non-default network choice.
async fn open_sync_backend(
    cfg: &NodeConfig,
    boot: &Boot,
    syncs: Registry,
) -> Result<Arc<dyn SyncBackend>> {
    let ctx = SyncCtx {
        secret: boot.secret.clone(),
        network_seed: boot.subkeys.docs_namespace_seed,
        store_dir: cfg.docs_store_dir.clone(),
    };
    let sync = syncs
        .open_sync(&cfg.settings.net_choice, ctx)
        .await
        .map_err(NetError::into_anyhow)?;
    say_custom_net(&cfg.settings.net_choice);
    Ok(sync)
}

/// The member context, the hyperdht binding and peer names from the file.
fn wire_members(cfg: &NodeConfig, boot: &Boot) -> (Wired, mpsc::UnboundedReceiver<MemberEvent>) {
    // The exit list is created here, before `RouteCtx`: the volume probe decides by it whom
    // to send 1 MiB to; `RouteCtx` then takes the same sender.
    let route_exits = Arc::new(watch::Sender::new(ExitChoice {
        exits: cfg.settings.route_exits.clone(),
        country: cfg.settings.route_country,
    }));
    let (members, event_rx, ok_probe_count, probe_interval_secs, ctx) = build_member_context(
        access_view(cfg),
        boot.id,
        &boot.subkeys,
        boot.name.clone(),
        cfg.probe_first_delay,
        cfg.settings.probe_interval().as_secs(),
        (route_exits.subscribe(), cfg.settings.probe_full_cycle),
    );
    super::transports_hyper::admit_members_on_hyper(boot, &members);
    let peer_names = preload_peer_names_into_members(cfg, boot, &members);
    (
        Wired {
            members,
            ok_probe_count,
            probe_interval_secs,
            ctx,
            route_exits,
            peer_names,
        },
        event_rx,
    )
}

/// The block list, resolver, port table and exit clients.
fn serve_parts(cfg: &NodeConfig) -> Result<ServeParts> {
    let (blocked_domains, check_cfg, resolver) = build_resolver_context(cfg)?;
    let exit_hosts = Arc::new(cfg.exit_hosts.clone());
    let ports = PublishedPortsTable::with_devices(
        cfg.settings.ports_published.clone(),
        cfg.settings.ports_devices.clone(),
    );
    let sites = SitesTable::new(cfg.settings.ports_sites.clone());
    let exit_clients = Clients::default();
    let exit_traffic = ExitTraffic::with_path(cfg.exit_traffic_path.clone());
    Ok(ServeParts {
        blocked_domains,
        check_cfg,
        resolver,
        exit_hosts,
        ports,
        sites,
        log_readers: LogReaders::new(cfg.settings.log_readers.clone()),
        exit_clients,
        exit_traffic,
    })
}

/// Puts the assembled pieces into `Net`.
fn assemble_net(
    sync_backend: Arc<dyn SyncBackend>,
    wired: Wired,
    serve: ServeParts,
    built: Built,
    found_tx: mpsc::Sender<PeerAddr>,
) -> Net {
    Net {
        sync_backend,
        members: wired.members,
        ok_probe_count: wired.ok_probe_count,
        probe_interval_secs: wired.probe_interval_secs,
        route_exits: wired.route_exits,
        ctx: wired.ctx,
        blocked_domains: serve.blocked_domains,
        check_cfg: serve.check_cfg,
        resolver: serve.resolver,
        exit_hosts: serve.exit_hosts,
        exit_on: built.exit_on,
        exit_iface: built.exit_iface,
        exit_internal: built.exit_internal,
        exit_resolver: built.exit_resolver,
        direct_iface: built.direct_iface,
        exit_announce_wakeup: built.exit_announce_wakeup,
        domain_list_cell: built.domain_list_cell,
        exit_clients: serve.exit_clients,
        exit_traffic: serve.exit_traffic,
        stack: built.stack,
        found_tx,
        ports: serve.ports,
        sites: serve.sites,
        log_readers: serve.log_readers,
        peer_names: wired.peer_names,
    }
}

/// The node's sync registry: `"mem"` (in memory, its own hub per call) and `"mesh"` (its own membership
/// by flooding and its own replicas).
pub(super) fn sync_registry() -> Registry {
    let mut registry = Registry::new();
    registry.add_sync(
        crate::members::sync::replica::NAME,
        crate::members::sync::replica::sync_ctor(),
    );
    registry.add_sync(
        "mem",
        crate::transport::net::mem::sync_ctor(crate::transport::net::mem::MemSyncNet::new()),
    );
    registry
}

/// One log line about a non-default network choice; with the default — no line.
fn say_custom_net(net: &NetChoice) {
    if *net != NetChoice::default() {
        let (t, d) = (net.transports.join(", "), net.discovery.join(", "));
        let s = &net.sync;
        say(
            "net",
            format!("non-default network choice: transport {t}; discovery {d}; sync {s}"),
        );
    }
}

/// The test knob opens the view at once; a live node waits for the first verdicts.
fn access_view(cfg: &NodeConfig) -> AccessView {
    match cfg.open_list {
        true => AccessView::open(),
        false => AccessView::pending(),
    }
}

#[cfg(test)]
#[path = "network_sync_tests.rs"]
mod sync_tests;

#[cfg(test)]
#[path = "network_mesh_tests.rs"]
mod mesh_tests;
