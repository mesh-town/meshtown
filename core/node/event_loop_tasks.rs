//! Tasks of the node loop: invite and sync with a peer, address cache saves, the periodic `hello`
//! and the periodic status line.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use bytes::Bytes;

use crate::members::hello::hello_text;
use crate::members::membership::Members;
use crate::node::output::{say, short_peer_id};
use crate::node::telemetry;
use crate::proxy::domains::DomainList;
use crate::site_checks::checks::Checks;
use crate::transport::net::{AddrHint, Membership, PeerId};
use crate::transport::net_mainline;
use crate::transport::peers_cache::{self, PeersCache};

/// Invites a peer into the gossip topic and starts a domain list sync with it.
///
/// join — on every Up, from both sides: with counter-calls Up may arrive on both from
/// respond, and "only the initiator invites" would leave the topic empty.
pub(super) async fn invite_and_sync(peer: PeerId, swarm: &dyn Membership, domains: &DomainList) {
    match swarm.join(&[peer]).await {
        Ok(()) => say(
            "gossip",
            format!("inviting {} to the topic", short_peer_id(&peer)),
        ),
        Err(e) => say(
            "gossip",
            format!("couldn't invite {}: {e}", short_peer_id(&peer)),
        ),
    }
    match domains.sync_shared_with(peer).await {
        Ok(()) => say(
            "docs",
            format!("syncing the network document with {}", short_peer_id(&peer)),
        ),
        Err(e) => say(
            "docs",
            format!(
                "couldn't start syncing with {}: {e:#}",
                short_peer_id(&peer)
            ),
        ),
    }
}

/// Collects and, if changed, writes to disk the address cache of a confirmed member
/// (`MemberEvent::Up`).
pub(super) fn remember_peer_and_save(
    cache: &mut PeersCache,
    peer: PeerId,
    selected: Option<AddrHint>,
) {
    // An entry without addresses (an incoming session, a relayed one) is rejected by the cache.
    let entry = peers_cache::entry_for(None, peer, selected.as_ref(), net_mainline::unix_now());
    if cache.remember(entry, net_mainline::unix_now()) {
        save_cache(cache);
    }
}

/// Writes the address cache to disk; an error is a log line, not a failure.
pub(super) fn save_cache(cache: &PeersCache) {
    if let Err(e) = cache.save() {
        say("cache", format!("address cache not written: {e}"));
    }
}

/// Log line about a connection to a member coming up.
pub(super) fn up_line(who: impl std::fmt::Display, count: usize) -> String {
    format!("+ {} (peers: {})", who, count)
}

/// Log line about a member vanishing.
pub(super) fn down_line(who: impl std::fmt::Display, reason: &str, count: usize) -> String {
    format!("- {}: {reason} (peers: {})", who, count)
}

/// Broadcasts the periodic `hello` into the gossip topic if the network has at least one member.
pub(super) async fn broadcast_hello(
    swarm: &dyn Membership,
    id: PeerId,
    members: &Members,
    hello_count: u64,
) -> u64 {
    if members.count() == 0 {
        return hello_count;
    }
    let hello_count = hello_count + 1;
    let text = hello_text(id, hello_count);
    if let Err(e) = swarm.broadcast(Bytes::from(text)).await {
        say("gossip", format!("send error: {e}"));
    }
    hello_count
}

/// Logs the node's periodic status: members, gossip neighbors, domains, checks, memory.
pub(super) async fn log_periodic_status(
    members: &Members,
    gossip_neighbor_count: &Arc<AtomicUsize>,
    domains: &DomainList,
    checks: &Checks,
) {
    let rss = telemetry::rss_kib().0;
    let rss_text = if rss == 0 {
        "n/a".to_string()
    } else {
        rss.to_string()
    };
    let domains_text = domains
        .count()
        .await
        .map(|n| n.to_string())
        .unwrap_or_else(|_| "n/a".to_string());
    let checks_text = checks
        .own_count()
        .await
        .map(|n| n.to_string())
        .unwrap_or_else(|_| "n/a".to_string());
    say(
        "status",
        format!(
            "peers {}, gossip neighbors {}, domains {domains_text}, checks {checks_text}, {}, memory {rss_text} KiB",
            members.count(),
            gossip_neighbor_count.load(Ordering::Relaxed),
            members.conns_text(),
        ),
    );
}
