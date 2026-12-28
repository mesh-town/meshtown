//! Reads the running node and telemetry in one pass (`Inputs`), without the pure assembly logic —
//! that lives in `build.rs`.

use crate::transport::net::PeerId;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::Ordering;
#[cfg(test)]
use std::time::Duration;
use std::time::Instant;

use crate::config::config_file::{IfaceFilter, ListenAccess};
use crate::members::access::report::{members_reply, vote_summary, VoteSummary};
use crate::node::program_version;
use crate::node::RunningNode;
use crate::ports_sharing::sites::SiteView;
use crate::ports_sharing::PortView;
use crate::proxy::ProxyFace;
use crate::site_checks::geoip;
use crate::web_gui::auth::access::{lan_addrs, IfaceAddr};
use crate::web_gui::auth::iface_nets::admitted_lan;
use crate::web_gui::auth::iface_os::current_view;
use crate::web_gui::{MembersInfo, MembersReply, NodeSnapshot, PortsInfo, SocksInfo};

use super::admission::admission_refused;
use super::build::{build, socks_lan, Inputs};
use super::doc_cache::DocCache;
use super::exit_load::LoadInputs;
use super::ports::build_ports;
use super::sites::build_network_sites;
use crate::clock::unix_secs;

/// Addresses of this machine on the networks open to the proxy (empty with `localhost`).
fn socks_lan_addrs(access: ListenAccess, ifaces: &IfaceFilter) -> Vec<IfaceAddr> {
    admitted_lan(access, ifaces, &current_view(), lan_addrs())
}

/// Result of one collection: the snapshot, the list of known domain names (needed only by the action gates of
/// `node_ctl` — `check_domain`/`check_all`/`add_domain`/`remove_domain`) and the flag of a partial
/// collection (the domains could not be fetched — the caller keeps the previous list).
pub(crate) struct Collected {
    pub snap: NodeSnapshot,
    pub domains: Vec<String>,
    pub partial: bool,
    /// When the collection finished; `snapshot_age_ms` of the page is measured from it.
    pub collected_at: tokio::time::Instant,
}

fn country_texts(countries: HashMap<PeerId, geoip::Country>) -> HashMap<PeerId, String> {
    countries
        .into_iter()
        .map(|(id, c)| (id, c.as_str().to_string()))
        .collect()
}

/// The peers' program versions plus this node's own.
fn with_own_version(
    node: &RunningNode,
    mut versions: HashMap<PeerId, String>,
) -> HashMap<PeerId, String> {
    versions.insert(
        node.id,
        program_version::current_program_version().to_string(),
    );
    versions
}

/// Collects the node snapshot: document parts go through the `cache` (`DocCache`), the rest is
/// synchronous reads of live state and the own program version on every tick, then the pure
/// `build`. An error or timeout of any document read leaves the matching field empty and sets
/// `partial: true` (such a read does not enter the cache); nothing is logged (when the node stops
/// this is expected).
pub(crate) async fn collect(
    node: &RunningNode,
    self_name: Option<&str>,
    cache: &mut DocCache,
) -> Collected {
    let now_unix = unix_secs();
    let (parts, partial) = cache.read_doc_parts_cached(node, now_unix).await;
    let face = node.proxy_face.borrow().clone();
    let turned_away = turned_away_of(node, &parts.exits);
    let inputs = Inputs {
        id: node.id,
        me: node.domains.me(),
        self_name,
        members: node.members.ids(),
        peer_names: node.members.names(),
        neighbors: node.gossip_neighbor_count.load(Ordering::Relaxed) as u64,
        votes: votes_of(node),
        excluded: excluded_of(node),
        socks: face.addr,
        socks_access: socks_access_of(&face),
        socks_ifaces: face.ifaces,
        exit_on: node.exit_on.load(Ordering::Relaxed),
        exit_iface: exit_iface_of(node),
        exit_clients: node.exit_clients.active_peers_at(Instant::now()),
        relay_serving: *node.relay_serving.borrow(),
        exit_rates: node.exit_traffic.rates_at(Instant::now()),
        exit_totals: node
            .exit_traffic
            .totals(crate::exit::traffic_store::day_of(unix_secs())),
        exits: parts.exits,
        countries: country_texts(parts.countries),
        program_versions: with_own_version(node, parts.program_versions),
        chosen_exits: node.route.chosen_exits(),
        exit_country: node.route.exit_country(),
        domain_names: parts.list,
        check_views: parts.views,
        in_progress: node.checks.domains_in_progress(),
        exit_in_progress: node.checks.domains_checking_exits(),
        exit_checks: node.checks.exit_results(),
        telemetry: node.telemetry.view(),
        addr: crate::invite::own_addr(&node.stack, node.id),
        now_unix,
        now_instant: Instant::now(),
        cached_seen: (*node.cached_peers).clone(),
        doc_seen: parts.doc_seen,
        load: load_of(node, parts.exit_loads, turned_away),
    };

    let mut collected = build(inputs);
    collected.snap.ports = ports_of(node, &parts.port_views, &parts.site_views);
    collected.partial = partial;
    collected
}

/// The load data of the snapshot.
fn load_of(
    node: &RunningNode,
    records: HashMap<PeerId, crate::exit::load::ExitLoad>,
    turned_away: HashMap<PeerId, (u64, u64)>,
) -> LoadInputs {
    LoadInputs {
        records,
        own: own_load_of(node),
        turned_away,
    }
}

/// The live load of the process's exit, only while the exit of this network is on.
fn own_load_of(node: &RunningNode) -> Option<crate::exit::LoadView> {
    let on = node.exit_on.load(Ordering::Relaxed);
    on.then(|| crate::exit::ExitLimits::process().load_view(Instant::now()))
}

/// This client's local refusal signs for the exits that may carry the traffic, from the pool of
/// this network.
fn turned_away_of(
    node: &RunningNode,
    serving: &HashMap<PeerId, bool>,
) -> HashMap<PeerId, (u64, u64)> {
    let now = Instant::now();
    let pool = &node.proxy.pool;
    let asked = node.route.choice().asked(serving);
    super::exit_load::turned_away_map(&asked, |id| pool.exit_busy(id, now))
}

/// The configured exit interface with its live state, if any.
fn exit_iface_of(node: &RunningNode) -> Option<(String, crate::iface_bind::IfaceState)> {
    node.exit_iface.current().map(|n| {
        let state = crate::iface_bind::state_of(&n);
        (n.to_string(), state)
    })
}

/// The published ports with their live state on this node.
fn ports_of(node: &RunningNode, port_views: &[PortView], site_views: &[SiteView]) -> PortsInfo {
    let mut info = build_ports(
        port_views,
        node.id,
        &node.members.names(),
        &node.members.ids(),
        node.ports.published_with_state(),
        node.opener.bind_states(),
    );
    for row in &mut info.published {
        row.device = node.ports.device_address(row.proto, row.port);
    }
    info.own_sites = own_sites_of(&node.sites);
    let (names, online) = (node.members.names(), node.members.ids());
    info.network_sites = build_network_sites(site_views, node.id, &names, &online);
    info
}

/// Own sites with the state of their last check.
fn own_sites_of(sites: &crate::ports_sharing::SitesTable) -> Vec<crate::web_gui::OwnSite> {
    let row = |(site, state): (crate::ports_sharing::Site, crate::ports_sharing::SiteState)| {
        crate::web_gui::OwnSite {
            name: site.name,
            ports: site.ports,
            state: state.as_str().into(),
        }
    };
    sites.sites_with_state().into_iter().map(row).collect()
}

/// The SOCKS access mode together with the LAN addresses it is reachable on.
fn socks_access_of(face: &ProxyFace) -> (ListenAccess, Vec<IfaceAddr>) {
    (face.access, socks_lan_addrs(face.access, &face.ifaces))
}

/// The `SocksInfo` of a proxy front, built the same way for a node snapshot and for a slot without a node.
pub(in crate::node::node_ctl) fn socks_of_face(face: &ProxyFace) -> SocksInfo {
    let (access, lan) = socks_access_of(face);
    SocksInfo {
        enabled: face.addr.is_some(),
        listen: face.addr.map(|a| a.to_string()),
        pac_url: face.addr.map(crate::proxy::pac_url),
        access: access.as_str().to_string(),
        lan: socks_lan(face.addr, lan),
        ifaces: face.ifaces.to_state(),
        strict: crate::proxy::pac_strict(),
    }
}

/// Nodes with an exclusion record in the published verdicts; nothing published yet — an empty set.
fn excluded_of(node: &RunningNode) -> HashSet<PeerId> {
    let Some(v) = node.access.view.verdicts() else {
        return HashSet::new();
    };
    v.ledger.excluded.keys().copied().collect()
}

/// The member list built from the published verdicts; `None` until they are published. Never recomputes.
fn reply_now(node: &RunningNode) -> Option<MembersReply> {
    let v = node.access.view.verdicts()?;
    Some(members_reply(
        &v,
        &node.members,
        &node.current_name(),
        &node.access.view.refusals(),
        None,
    ))
}

/// The published verdicts as a summary for the page; nothing published yet — an empty one.
fn votes_of(node: &RunningNode) -> VoteSummary {
    reply_now(node).map_or_else(VoteSummary::default, |r| vote_summary(&r))
}

/// Rewrites the members block of a snapshot from the live node: the count, the gossip neighbours and the
/// pending requests are read at every call, so a page opened after a pause does not show a stale block.
pub(in crate::node::node_ctl) fn overlay_members(snap: &mut NodeSnapshot, node: &RunningNode) {
    let reply = reply_now(node);
    let votes = reply
        .as_ref()
        .map_or_else(VoteSummary::default, vote_summary);
    snap.members = MembersInfo {
        count: node.members.count() as u64,
        gossip_neighbors: node.gossip_neighbor_count.load(Ordering::Relaxed) as u64,
        me_excluded: votes.me_excluded,
        admitting: votes.admitting,
        me_pending: votes.me_pending,
        admission_refused: reply.as_ref().is_some_and(admission_refused),
        closed: node
            .access
            .view
            .verdicts()
            .is_some_and(|v| v.ledger.closed.is_some()),
    };
}

/// Rewrites the exit interface of a snapshot from the live node: it can change between two collections.
pub(in crate::node::node_ctl) fn overlay_exit_interface(
    snap: &mut NodeSnapshot,
    node: &RunningNode,
) {
    snap.exit.interface = exit_iface_of(node)
        .as_ref()
        .map(super::exit_info::exit_iface_info);
}

#[cfg(test)]
#[path = "collect_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "collect_country_tests.rs"]
mod country_tests;

#[cfg(test)]
#[path = "collect_program_version_tests.rs"]
mod program_version_tests;

#[cfg(test)]
#[path = "collect_admission_tests.rs"]
mod admission_tests;

#[cfg(test)]
#[path = "collect_iface_tests.rs"]
mod iface_tests;

#[cfg(test)]
#[path = "collect_sites_tests.rs"]
mod sites_tests;
