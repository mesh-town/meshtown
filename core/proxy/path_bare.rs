//! The bare route: the proxy has no network (no `ProxyConfig`) and the strict mode is off, so a TCP request goes
//! straight to the target. It goes like the direct route of the node: the own DoH resolver finds the address and the
//! socket is bound to the interface of the node, so a VPN does not take it back. There is no route choice and no exit.
//! A child of `path`: it reuses the refusal type and the upstream wrapper.

use std::net::{IpAddr, SocketAddr};
use std::sync::LazyLock;

use tokio::net::TcpStream;

use tokio::time::timeout;

use crate::iface_bind::connect_tcp;
use crate::node::output::say;
use crate::node::tcp_tune::disable_nagle;
use crate::site_checks::doh::{self, Resolver, DEFAULT_DOH};
use crate::site_checks::reachability::{CheckConfig, DEFAULT_USER_AGENT};
use crate::transport::net_hyper::iface_hook::tunnel_iface;

use super::super::open::ClientKind;
use super::super::outcome::ProxyOutcome;
use super::super::outside;
use super::super::serve::DIRECT_TCP_CONNECT_TIMEOUT;
use super::super::socks5::Target;
use super::tunnel_addr::refuse_tunnel_address;
use super::{relay_tcp, OpenRefused, OpenedUpstream, Upstream};

/// The route label of this path in the journal.
pub(crate) const LABEL: &str = "direct (no network)";

/// The one resolver of the process: the own DoH resolver, as on the exit path of the service. Its DoH connections stay
/// off the tunnel interface. `None` — it could not be created.
static RESOLVER: LazyLock<Option<Resolver>> = LazyLock::new(|| {
    let limits = CheckConfig::default().limits;
    let resolver = Resolver::new(DEFAULT_DOH, limits, DEFAULT_USER_AGENT.to_string()).ok()?;
    Some(resolver.with_fallback(tunnel_iface()))
});

/// The target address: an IP address as is, a domain through the own resolver (within the connect timeout); the
/// first address that is not unusable.
async fn address_of(target: &Target, port: u16) -> Option<SocketAddr> {
    let domain = match target {
        Target::Ip(ip) => return Some(SocketAddr::new(*ip, port)),
        Target::Domain(domain) => domain,
    };
    let resolver = RESOLVER.as_ref()?;
    let found = timeout(DIRECT_TCP_CONNECT_TIMEOUT, resolver.resolve_cached(domain)).await;
    let ip = found
        .ok()?
        .ok()?
        .into_iter()
        .find(|ip| !doh::is_unusable(*ip))?;
    Some(SocketAddr::new(IpAddr::V4(ip), port))
}

/// Puts addresses into the cache of the resolver — only for tests, to answer without a network.
#[cfg(all(test, feature = "net-hyper"))]
pub(crate) fn seed_resolver_for_tests(domain: &str, addrs: Vec<std::net::Ipv4Addr>) {
    if let Some(resolver) = RESOLVER.as_ref() {
        resolver.seed_cache_for_tests(domain, addrs);
    }
}

/// Opens a TCP connection to the target with the own DoH resolver. An `Outside` or `OutsideMember` client gets a
/// refusal for a closed address, as on the direct route.
pub(crate) async fn open_bare(
    target: &Target,
    port: u16,
    (kind, tag): (ClientKind, &'static str),
) -> Result<OpenedUpstream, OpenRefused> {
    say("route", format!("{target}:{port} → {LABEL}"));
    let Some(addr) = address_of(target, port).await else {
        say(tag, format!("{target}: address not found"));
        return Err(OpenRefused::new(ProxyOutcome::refused(
            LABEL,
            "address not found",
        )));
    };
    if kind.closes_local() && outside::address_closed(addr.ip()) {
        say(tag, format!("{addr}: {}", outside::CLOSED_REASON));
        return Err(outside::refusal());
    }
    let iface_set = tunnel_iface().current().is_some();
    refuse_tunnel_address(addr, LABEL, iface_set, tag).await?;
    connect(addr, tag).await
}

/// Connects to `addr` within the timeout.
async fn connect(addr: SocketAddr, tag: &'static str) -> Result<OpenedUpstream, OpenRefused> {
    let attempt = timeout(
        DIRECT_TCP_CONNECT_TIMEOUT,
        connect_tcp(addr, tunnel_iface().current()),
    )
    .await;
    let timed_out = attempt.is_err();
    match attempt {
        Ok(Ok(tcp)) => {
            disable_nagle(&tcp);
            Ok(OpenedUpstream {
                route_label: LABEL.to_string(),
                upstream: Upstream::Tcp(tcp),
            })
        }
        _ => {
            say(tag, format!("{addr}: connection did not open"));
            Err(OpenRefused {
                outcome: ProxyOutcome::refused(LABEL, "connection did not open"),
                timed_out,
                gateway_refused: false,
            })
        }
    }
}

/// Writes `prefix` to the target and carries the bytes both ways to the end of the transfer.
pub(crate) async fn relay_bare(
    opened: OpenedUpstream,
    client: TcpStream,
    prefix: &[u8],
) -> ProxyOutcome {
    match opened.upstream {
        Upstream::Tcp(tcp) => relay_tcp(opened.route_label, tcp, client, prefix).await,
        _ => ProxyOutcome::refused(opened.route_label, "no direct connection"),
    }
}
