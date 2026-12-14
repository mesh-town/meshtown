//! The route to the client of an SSH session: does it stay outside the VPN? The parts are plain functions of the
//! text that `ip route get fibmatch` prints; the call of `ip` is the only system call.

// Only Linux checks the session and installs the service with `sudo`; the other builds use the tested parts only.
#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

use std::net::IpAddr;

/// The routes that carry all traffic: a VPN takes them over.
const WIDE_ROUTES: [&str; 7] = [
    "default",
    "0.0.0.0/0",
    "::/0",
    "0.0.0.0/1",
    "128.0.0.0/1",
    "::/1",
    "8000::/1",
];

/// The address in a text, without a zone (`fe80::1%eth0`), with an IPv4-mapped address as IPv4.
pub(crate) fn clean_address(text: &str) -> Option<IpAddr> {
    let bare = text.split('%').next()?;
    let ip: IpAddr = bare.parse().ok()?;
    match ip {
        IpAddr::V6(v6) => Some(v6.to_ipv4_mapped().map_or(ip, IpAddr::V4)),
        v4 => Some(v4),
    }
}

/// Whether the output of `ip route get fibmatch` shows a route that is more exact than a route for all traffic.
/// A failure of `ip`, no output and an output of an unknown form give `false`.
pub(crate) fn stays_outside(output: Result<String, String>) -> bool {
    let Ok(text) = output else {
        return false;
    };
    let first = text
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().next());
    first.is_some_and(is_exact_route)
}

fn is_exact_route(word: &str) -> bool {
    match (WIDE_ROUTES.contains(&word), word) {
        (true, _) => false,
        (_, "local") => true,
        _ => is_address_or_prefix(word),
    }
}

fn is_address_or_prefix(word: &str) -> bool {
    let (address, length) = word.split_once('/').unwrap_or((word, "0"));
    address.parse::<IpAddr>().is_ok() && length.parse::<u8>().is_ok()
}

/// The places of the `ip` program; `PATH` is not searched, as the user can change it.
pub(crate) const IP_PATHS: [&str; 4] = ["/usr/sbin/ip", "/sbin/ip", "/usr/bin/ip", "/bin/ip"];

/// Whether the route to `client` is more exact than a route for all traffic. `run` gets the arguments for `ip`.
pub(crate) fn route_is_outside(
    client: IpAddr,
    run: impl FnOnce(&[String]) -> Result<String, String>,
) -> bool {
    let args = ["route", "get", "fibmatch", &client.to_string()].map(String::from);
    stays_outside(run(&args))
}

/// Runs the first `ip` that exists with `args` and gives what it printed.
#[cfg(target_os = "linux")]
pub(crate) fn run_ip(args: &[String]) -> Result<String, String> {
    let program = IP_PATHS.iter().find(|p| std::path::Path::new(p).is_file());
    let program = program.ok_or("no ip program")?;
    let out = std::process::Command::new(program)
        .args(args)
        .env("LC_ALL", "C")
        .output()
        .map_err(|e| e.to_string())?;
    match out.status.success() {
        true => Ok(String::from_utf8_lossy(&out.stdout).into_owned()),
        false => Err(String::from_utf8_lossy(&out.stderr).into_owned()),
    }
}

#[cfg(test)]
#[path = "route_tests.rs"]
mod tests;
