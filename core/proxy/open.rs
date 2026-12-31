//! The one place where a proxy connection opens its target: SOCKS5 `CONNECT` and HTTP proxying both call it.
//!
//! What it does: takes the decision in a fixed order. A name the guest uses goes to its host and never
//! leaves through the exit, directly or by DNS. Then a connection marked `direct` goes out from this node
//! without route choice; a `.meshtown` host is answered by the node itself; any other target goes by the route.
//! A connection to the UDP gateway of an exit gets the filter of the used names in front of its write half.
//! What it does not do: it does not read the request and does not answer the client.

use std::net::IpAddr;

use super::front::NetDirectory;
use super::outside::{open_for_outside, refuse_gateway};
use super::path::{open_marked_direct, OpenRefused, OpenedUpstream};
use super::serve::ProxyConfig;
use super::sites::open_used_site;
use super::socks5::Target;

/// The kind of a proxy client: it decides the route policy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ClientKind {
    /// The usual client: the route is chosen by the route rules.
    Usual,
    /// A client from the local network without a mark: the route is that of a usual client, but the addresses of
    /// this computer are closed, except `arrived`, the address the client connected to.
    LocalNet { arrived: Option<IpAddr> },
    /// The client marked its connection `direct`: it goes out from this node without route choice.
    Direct,
    /// A client from outside the mesh: the members' names, sites and UDP gateway are closed, and so are the
    /// closed addresses on the direct route.
    Outside,
    /// An outside client with the rights of a member node: it opens what a usual client opens, but the closed
    /// addresses, the UDP gateway and the UDP stay closed.
    OutsideMember,
}

impl ClientKind {
    /// Whether the client has no UDP.
    pub(crate) fn closes_udp(self) -> bool {
        matches!(self, ClientKind::Outside | ClientKind::OutsideMember)
    }
}

/// Opens `target:port` for a client. `kind` comes from the SOCKS5 login and the address of the client; an HTTP
/// client is `Usual` or `LocalNet`. `tag` names the face in the journal.
pub(crate) async fn open_request(
    cfg: &ProxyConfig,
    nets: &NetDirectory,
    target: &Target,
    port: u16,
    kind: ClientKind,
    tag: &'static str,
) -> Result<OpenedUpstream, OpenRefused> {
    if kind == ClientKind::Outside {
        return open_for_outside(cfg, nets, target, port, tag).await;
    }
    if kind == ClientKind::OutsideMember
        && crate::exit::is_gateway_target(&target.to_string(), port)
    {
        return refuse_gateway(tag, target, port);
    }
    if let Some(hit) = nets.used_site(target) {
        return open_used_site(nets, hit, port, tag).await;
    }
    let opened = match kind {
        ClientKind::Direct => open_marked_direct(cfg, target, port, tag).await,
        // `Outside` never gets here: `open_for_outside` took it above.
        ClientKind::Usual
        | ClientKind::LocalNet { .. }
        | ClientKind::Outside
        | ClientKind::OutsideMember => {
            super::mesh::open::open_target(cfg, nets, target, port, (kind, tag)).await
        }
    }?;
    match crate::exit::is_gateway_target(&target.to_string(), port) {
        true => Ok(opened.gated(nets, tag)),
        false => Ok(opened),
    }
}
