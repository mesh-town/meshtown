//! The network as the hold tunnel sees it: the primary interface and its router, from the system's global IPv4 state.
//! The device of the hold tunnel itself never becomes the primary interface, so the answer stays the physical one.

use crate::tunnel::service::mac::scutil;

/// The state key that names the primary interface and the router.
const KEY: &str = "State:/Network/Global/IPv4";

pub(crate) use crate::tunnel::service::unix::held::{Look, Net};

impl Net {
    /// The interface is a tunnel device (the hold tunnel's own, or another VPN's).
    pub(crate) fn is_tunnel(&self) -> bool {
        self.iface.starts_with("utun")
    }
}

/// The look at the network now. Blocks: callers run it off the tunnel's runtime.
pub(in crate::tunnel) fn look() -> Look {
    look_of(scutil::run(&[], &format!("show {KEY}\n")))
}

/// The look for what `scutil` gave: an error is no answer; text without the pair is no network.
pub(super) fn look_of(result: anyhow::Result<String>) -> Look {
    match result {
        Err(_) => Look::Silent,
        Ok(text) => parse_primary(&text).map_or(Look::Down, Look::Net),
    }
}

/// The network now; none while there is no primary interface or the system does not answer in time.
/// Blocks: callers run it off the tunnel's runtime.
pub(in crate::tunnel) fn primary() -> Option<Net> {
    match look() {
        Look::Net(net) => Some(net),
        Look::Down | Look::Silent => None,
    }
}

/// The value of `name : value` in the dictionary `scutil` prints.
fn field<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    text.lines().find_map(|line| {
        let (key, value) = line.split_once(" : ")?;
        (key.trim() == name).then(|| value.trim())
    })
}

/// The interface and the router out of the output of `show State:/Network/Global/IPv4`.
pub(super) fn parse_primary(text: &str) -> Option<Net> {
    let iface = field(text, "PrimaryInterface")?.to_string();
    let router = field(text, "Router")?.parse().ok()?;
    Some(Net { iface, router })
}

#[cfg(test)]
#[path = "held_net_tests.rs"]
mod tests;
