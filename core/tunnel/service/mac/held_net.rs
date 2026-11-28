//! The network as the hold tunnel sees it: the primary interface and its router, from the system's global IPv4 state.
//! The device of the hold tunnel itself never becomes the primary interface, so the answer stays the physical one.

use std::io::{Read, Write};
use std::net::IpAddr;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The state key that names the primary interface and the router.
const KEY: &str = "State:/Network/Global/IPv4";

/// The fingerprint of the network: a change of either part means the tunnel has to be built again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Net {
    pub(crate) iface: String,
    pub(crate) router: IpAddr,
}

impl Net {
    /// The interface is a tunnel device (the hold tunnel's own, or another VPN's).
    pub(crate) fn is_tunnel(&self) -> bool {
        self.iface.starts_with("utun")
    }
}

/// How long the system may take to answer.
const WAIT: Duration = Duration::from_secs(2);

/// The network now; none while there is no primary interface or the system does not answer in time.
/// Blocks: callers run it off the tunnel's runtime.
pub(in crate::tunnel::service) fn primary() -> Option<Net> {
    primary_with("/usr/sbin/scutil", &[], WAIT)
}

/// `program` is asked for the key; a program that is still silent after `wait` is killed.
fn primary_with(program: &str, args: &[&str], wait: Duration) -> Option<Net> {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut stdin = child.stdin.take()?;
    let _ = stdin.write_all(format!("show {KEY}\n").as_bytes());
    drop(stdin);
    let end = Instant::now() + wait;
    while child.try_wait().ok()?.is_none() {
        if Instant::now() >= end {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let mut text = String::new();
    child.stdout.take()?.read_to_string(&mut text).ok()?;
    parse_primary(&text)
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
