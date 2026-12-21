//! The bare route: the proxy has no network (no `ProxyConfig`) and the strict mode is off, so a TCP request goes
//! straight to the target. The system resolver finds the address; there is no route choice and no exit.
//! A child of `path`: it reuses the refusal type and the upstream wrapper.

use std::net::{IpAddr, SocketAddr};

use tokio::net::{lookup_host, TcpStream};
use tokio::time::timeout;

use crate::node::output::say;
use crate::node::tcp_tune::disable_nagle;
use crate::site_checks::doh;

use super::super::open::ClientKind;
use super::super::outcome::ProxyOutcome;
use super::super::outside;
use super::super::serve::DIRECT_TCP_CONNECT_TIMEOUT;
use super::super::socks5::Target;
use super::{relay_tcp, OpenRefused, OpenedUpstream, Upstream};

/// The route label of this path in the journal.
pub(crate) const LABEL: &str = "direct (no network)";

/// The target address: an IP address as is, a domain through the system resolver (within the connect timeout).
async fn address_of(target: &Target, port: u16) -> Option<SocketAddr> {
    let domain = match target {
        Target::Ip(ip) => return Some(SocketAddr::new(*ip, port)),
        Target::Domain(domain) => domain,
    };
    let found = timeout(
        DIRECT_TCP_CONNECT_TIMEOUT,
        lookup_host((domain.as_str(), port)),
    )
    .await;
    found
        .ok()?
        .ok()?
        .find(|addr| !matches!(addr.ip(), IpAddr::V4(v4) if doh::is_unusable(v4)))
}

/// Opens a TCP connection to the target with the system resolver. An `Outside` or `OutsideMember` client gets a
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
    connect(addr, tag).await
}

/// Connects to `addr` within the timeout.
async fn connect(addr: SocketAddr, tag: &'static str) -> Result<OpenedUpstream, OpenRefused> {
    let attempt = timeout(DIRECT_TCP_CONNECT_TIMEOUT, TcpStream::connect(addr)).await;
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
