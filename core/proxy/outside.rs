//! The policy of a client from outside the mesh (the SOCKS5 login `outside`).
//!
//! What it does: closes what belongs to the members. The `.meshtown` names, the used sites and the UDP gateway
//! get a plain refusal, with no answer page and no route choice. A closed address that is given as a number gets
//! the same refusal before the route choice. On the direct route it closes the addresses that the exit also
//! closes, and the addresses of this computer, for a name too.
//! What it does not do: it does not resolve a name that goes to an exit; the exit resolves it.

use super::front::NetDirectory;
use super::mesh::host::MeshHost;
use super::open::ClientKind;
use super::outcome::ProxyOutcome;
use super::path::{open_route_for, OpenRefused, OpenedUpstream};
use super::serve::ProxyConfig;
use super::socks5::Target;
use std::net::IpAddr;

/// The reason in the journal line and in the outcome.
pub(crate) const CLOSED_REASON: &str = "closed for outside clients";

/// The refusal of an outside client.
pub(crate) fn refusal() -> OpenRefused {
    OpenRefused::new(ProxyOutcome::refused("outside", CLOSED_REASON))
}

/// Whether an outside client may not connect to this address on the direct route.
pub(crate) fn address_closed(ip: IpAddr) -> bool {
    closed_unless_own(ip, crate::exit::is_own_address)
}

/// The check behind `address_closed`, with the probe of the own addresses as a parameter. It unwraps an IPv4 address
/// written as IPv6 (`::ffff:a.b.c.d`) first, so both forms get the same answer.
pub(super) fn closed_unless_own(ip: IpAddr, is_own: impl Fn(IpAddr) -> bool) -> bool {
    let ip = ip.to_canonical();
    crate::exit::is_forbidden(ip) || is_own(ip)
}

/// The address of a target that is given as a number, as an IP target or as a name.
fn number_of(target: &Target) -> Option<IpAddr> {
    match target {
        Target::Ip(ip) => Some(*ip),
        Target::Domain(name) => name.parse().ok(),
    }
}

/// Whether the target belongs to the members: a `.meshtown` host, a used site or the UDP gateway.
pub(super) fn is_inside(nets: &NetDirectory, target: &Target, port: u16) -> bool {
    MeshHost::parse(target).is_some()
        || nets.used_site(target).is_some()
        || crate::exit::is_gateway_target(&target.to_string(), port)
}

/// The plain refusal of the UDP gateway for an outside client with town access.
pub(crate) fn refuse_gateway(
    tag: &'static str,
    target: &Target,
    port: u16,
) -> Result<OpenedUpstream, OpenRefused> {
    crate::node::output::say(tag, format!("{target}:{port}: {CLOSED_REASON}"));
    Err(refusal())
}

/// Opens `target:port` for an outside client.
pub(crate) async fn open_for_outside(
    cfg: &ProxyConfig,
    nets: &NetDirectory,
    target: &Target,
    port: u16,
    tag: &'static str,
) -> Result<OpenedUpstream, OpenRefused> {
    if is_inside(nets, target, port) || number_of(target).is_some_and(address_closed) {
        crate::node::output::say(tag, format!("{target}:{port}: {CLOSED_REASON}"));
        return Err(refusal());
    }
    open_route_for(cfg, target, port, (ClientKind::Outside, tag)).await
}

#[cfg(test)]
#[path = "outside_tests.rs"]
mod tests;
