//! Addresses that exist only inside the VPN mode. The direct route refuses them before it connects: they never
//! answer, and the packets must not go to the local network. A child of `path`: it reuses the refusal type.

use std::net::{IpAddr, SocketAddr};
use std::time::Duration;

use crate::exit::is_gateway_target;
use crate::node::output::say;
use crate::site_checks::doh;

use super::super::outcome::ProxyOutcome;
use super::OpenRefused;

/// The wait before the refusal of the UDP gateway. Without it, tun2proxy opens a new connection for each packet.
const GATEWAY_REFUSAL_PAUSE: Duration = Duration::from_secs(1);

const NEEDS_EXIT: &str = "UDP needs an exit";
const VIRTUAL_ADDRESS: &str = "address of the virtual network";

/// Why the direct route must not connect to `addr`; `None` — it may connect. A virtual address is ours only when
/// our VPN can be on: always on a phone, on a computer when the direct route has an interface. Without that, the
/// address can belong to a different program that uses the same range.
fn refusal_reason(addr: SocketAddr, iface_set: bool) -> Option<&'static str> {
    let ip = addr.ip().to_canonical();
    if is_gateway_target(&ip.to_string(), addr.port()) {
        return Some(NEEDS_EXIT);
    }
    let vpn_possible = iface_set || cfg!(any(target_os = "ios", target_os = "android"));
    match ip {
        IpAddr::V4(v4) if vpn_possible && doh::is_fake_ip(v4) => Some(VIRTUAL_ADDRESS),
        _ => None,
    }
}

/// Refuses an address of the VPN mode: the UDP gateway after a pause, a virtual address at once.
pub(super) async fn refuse_tunnel_address(
    addr: SocketAddr,
    label: &str,
    iface_set: bool,
    tag: &'static str,
) -> Result<(), OpenRefused> {
    let Some(reason) = refusal_reason(addr, iface_set) else {
        return Ok(());
    };
    if reason == NEEDS_EXIT {
        tokio::time::sleep(GATEWAY_REFUSAL_PAUSE).await;
    }
    say(tag, format!("{addr}: {reason}"));
    Err(OpenRefused::new(ProxyOutcome::refused(label, reason)))
}

#[cfg(test)]
#[path = "path_tunnel_addr_tests.rs"]
mod tests;
