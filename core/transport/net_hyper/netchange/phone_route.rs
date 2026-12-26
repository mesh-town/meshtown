//! The route of a phone when the system names none. With the node's own tunnel up, an iPhone has no default route
//! with a gateway: the tunnel route has no gateway and the route of the physical interface is bound to it.

use super::source::{usable, Seen};

/// The route of the network: the route of the system, else (on a phone only) the physical interface.
pub(super) fn route_of<'a>(
    system: Option<&'a str>,
    seen: &'a [Seen],
    phone: bool,
) -> Option<&'a str> {
    system.or_else(|| phone.then(|| physical_route(seen)).flatten())
}

/// The interface that takes the phone to the network: `en0` (Wi-Fi), else the `en<N>` with the lowest number, else
/// `pdp_ip0` (cellular). Only an interface with a usable IPv4 address counts. The name leaves the own tunnel out: it
/// is a `utun<N>`. Its address does not identify it, and a router can give the same address to Wi-Fi.
pub(super) fn physical_route(seen: &[Seen]) -> Option<&str> {
    seen.iter()
        .filter(|(_, addrs)| addrs.iter().any(|a| usable(a).is_some()))
        .filter_map(|(name, _)| Some((rank(name)?, name.as_str())))
        .min()
        .map(|(_, name)| name)
}

/// The order of preference, lowest first; `None` — not a physical interface of a phone.
fn rank(name: &str) -> Option<(u8, u32)> {
    if name == "pdp_ip0" {
        return Some((1, 0));
    }
    let number = name.strip_prefix("en")?.parse().ok()?;
    Some((0, number))
}

#[cfg(test)]
#[path = "phone_route_tests.rs"]
mod tests;
