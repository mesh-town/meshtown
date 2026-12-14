//! The refusal to switch the VPN on from a session that the VPN can cut off: SSH from a client that the default
//! route would carry, or a session that cannot be told. The rule is checked on Linux only.

// Only Linux checks the session and installs the service with `sudo`; the other builds use the tested parts only.
#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

use std::net::IpAddr;

use super::session::Session;

const ADVICE: &str =
    "Run this command at the computer itself, or over SSH from a local network that is connected through a network card.";

/// The text of the refusal for a session, or `None` when the VPN may start. `outside` tells whether the route to
/// the client is more exact than a route for all traffic.
pub(crate) fn refusal(session: Session, outside: impl FnOnce(IpAddr) -> bool) -> Option<String> {
    match session {
        Session::Local => None,
        Session::Ssh(Some(client)) if outside(client) => None,
        Session::Ssh(Some(client)) => Some(format!(
            "This is an SSH session from {client}. The VPN can cut the way back to that address, and then you cannot reach this computer. {ADVICE}"
        )),
        Session::Ssh(None) => Some(format!(
            "This is an SSH session, and Mesh Town cannot find the address of the client. The VPN can cut the way back to it. {ADVICE}"
        )),
        Session::Unknown => Some(format!(
            "Mesh Town cannot tell if this is an SSH session. If you use tmux, screen or zellij, leave it first. {ADVICE}"
        )),
    }
}

/// Checks the session of this process. Nothing is changed when it refuses.
#[cfg(target_os = "linux")]
pub(crate) fn check_session() -> anyhow::Result<()> {
    use super::route::{route_is_outside, run_ip};
    use std::path::Path;
    let env = |name: &str| std::env::var(name).ok();
    let found = super::session::classify(std::path::Path::new("/proc"), &env, std::process::id());
    match refusal(found, |client| {
        route_is_outside(client, Path::new("/sys"), run_ip)
    }) {
        Some(text) => anyhow::bail!(text),
        None => Ok(()),
    }
}

/// Other systems have no rule yet.
#[cfg(not(target_os = "linux"))]
pub(crate) fn check_session() -> anyhow::Result<()> {
    Ok(())
}

#[cfg(test)]
#[path = "guard_tests.rs"]
mod tests;
