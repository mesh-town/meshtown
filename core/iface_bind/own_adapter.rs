//! The adapter the node's own tunnel creates on Windows (a Wintun adapter). One rule for the tunnel's route choice
//! (by the adapter's friendly name) and for the network-change fingerprint (by the address, see below).

use std::net::{IpAddr, Ipv4Addr};

/// The address of the tunnel adapter: `tun2proxy::TUN_IPV4`, which the copy of tun2proxy puts on it (a test holds
/// the two equal; the core does not see tun2proxy without the `tunnel` feature). On Windows the network monitor
/// gives an adapter's GUID, not its name, so the node knows its own adapter by this address.
#[cfg(target_os = "linux")]
pub(crate) const OWN_TUNNEL_V4: Ipv4Addr = Ipv4Addr::new(192, 0, 2, 33);
#[cfg(not(target_os = "linux"))]
pub(crate) const OWN_TUNNEL_V4: Ipv4Addr = Ipv4Addr::new(10, 0, 0, 33);

/// Whether `name` is the node's own tunnel adapter by its friendly name: another VPN's interface (`utun*`, `wg*`, ...)
/// is not.
pub(crate) fn is_own_adapter(name: &str) -> bool {
    name.to_ascii_lowercase().contains("wintun")
}

/// Whether an interface with this `name` and these addresses is the node's own tunnel adapter.
pub(crate) fn is_own_interface(name: &str, addrs: &[IpAddr]) -> bool {
    is_own_adapter(name) || addrs.contains(&IpAddr::V4(OWN_TUNNEL_V4))
}

#[cfg(test)]
#[path = "own_adapter_tests.rs"]
mod tests;
