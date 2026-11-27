//! The network as the hold tunnel sees it: the primary interface and its router, from the system's global IPv4 state.
//! The device of the hold tunnel itself never becomes the primary interface, so the answer stays the physical one.

use std::io::Write;
use std::net::IpAddr;
use std::process::{Command, Stdio};

/// The state key that names the primary interface and the router.
const KEY: &str = "State:/Network/Global/IPv4";

/// The fingerprint of the network: a change of either part means the tunnel has to be built again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Net {
    pub(crate) iface: String,
    pub(crate) router: IpAddr,
}

/// The network now; none while there is no primary interface or the system does not answer.
pub(super) fn primary() -> Option<Net> {
    let mut child = Command::new("/usr/sbin/scutil")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut stdin = child.stdin.take()?;
    stdin.write_all(format!("show {KEY}\n").as_bytes()).ok()?;
    drop(stdin);
    let out = child.wait_with_output().ok()?;
    parse_primary(&String::from_utf8_lossy(&out.stdout))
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
