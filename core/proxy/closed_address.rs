//! The one place that decides which addresses a client of the proxy may not open.
//!
//! What it does: tells a local program apart from a client of the local network, and checks an address of the
//! direct route for each kind of client. The check runs on the address that a name resolved to.
//! What it does not do: it does not check addresses behind an exit; the exit does that.

use std::net::{IpAddr, SocketAddr};

use crate::node::output::say;
use crate::web_gui::auth::iface_gate::{ingress, IfaceView};

use super::open::ClientKind;
use super::outcome::ProxyOutcome;
use super::outside;
use super::path::OpenRefused;

/// The kind of a client that has no mark in its login: `client` is its address, `local` is the address of this
/// computer that it connected to.
pub(crate) fn kind_of_client(
    view: &IfaceView,
    client: IpAddr,
    local: Option<IpAddr>,
) -> ClientKind {
    let client = client.to_canonical();
    if client.is_loopback() {
        return ClientKind::Usual;
    }
    ClientKind::LocalNet {
        arrived: arrival(view, client, local),
    }
}

/// `local`, if it belongs to the network that the client came from. Else the client could open a service of one
/// network from another one.
fn arrival(view: &IfaceView, client: IpAddr, local: Option<IpAddr>) -> Option<IpAddr> {
    let (IpAddr::V4(client), Some(IpAddr::V4(local))) = (client, local.map(|a| a.to_canonical()))
    else {
        return None;
    };
    let name = view.name_of(local)?;
    (ingress(view, client, Some(local)) == Some(name)).then_some(IpAddr::V4(local))
}

/// Whether a client of this kind may not open this address on the direct route.
pub(crate) fn is_closed(kind: ClientKind, ip: IpAddr) -> bool {
    match kind {
        ClientKind::Usual | ClientKind::Direct => false,
        ClientKind::Outside | ClientKind::OutsideMember => outside::address_closed(ip),
        ClientKind::LocalNet { arrived } => {
            closed_for_local_net(ip, arrived, crate::exit::on_this_computer)
        }
    }
}

/// The rule for a client of the local network, with the probe of this computer as a parameter.
fn closed_for_local_net(
    ip: IpAddr,
    arrived: Option<IpAddr>,
    on_this_computer: impl Fn(IpAddr) -> bool,
) -> bool {
    let ip = ip.to_canonical();
    // The probe does not know a link-local IPv6 address as its own, but a socket bound to the interface opens it.
    let link_local = matches!(ip, IpAddr::V6(v6) if v6.is_unicast_link_local());
    if ip.is_loopback() || ip.is_unspecified() || link_local {
        return true;
    }
    if arrived == Some(ip) {
        return false;
    }
    on_this_computer(ip)
}

/// The refusal of a closed address, with its line in the journal.
pub(crate) fn refuse_closed(
    kind: ClientKind,
    addr: SocketAddr,
    tag: &'static str,
) -> Result<(), OpenRefused> {
    if !is_closed(kind, addr.ip()) {
        return Ok(());
    }
    let (outcome, reason) = refusal_of(kind);
    say(tag, format!("{addr}: {reason}"));
    Err(OpenRefused::new(outcome))
}

/// The outcome and the reason of the journal line.
fn refusal_of(kind: ClientKind) -> (ProxyOutcome, &'static str) {
    const LOCAL_REASON: &str = "address of this computer";
    match kind {
        ClientKind::LocalNet { .. } => (
            ProxyOutcome::refused("local network", LOCAL_REASON),
            LOCAL_REASON,
        ),
        ClientKind::Usual
        | ClientKind::Direct
        | ClientKind::Outside
        | ClientKind::OutsideMember => (outside::refusal().outcome, outside::CLOSED_REASON),
    }
}

#[cfg(test)]
#[path = "closed_address_tests.rs"]
mod tests;
