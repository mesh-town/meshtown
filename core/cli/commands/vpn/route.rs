//! The route to the client of an SSH session: does it stay outside the VPN? The parts are plain functions of the
//! text that `ip route get fibmatch` prints; the call of `ip` is the only system call.

// Only Linux checks the session and installs the service with `sudo`; the other builds use the tested parts only.
#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

use std::net::IpAddr;
use std::path::Path;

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

/// Whether the output of `ip route get fibmatch` shows a route that is more exact than a route for all traffic, and
/// that leaves through a network card. `sys` is the root of the `/sys` folder. A failure of `ip`, no output, an
/// output of an unknown form, an address of this computer (`local`) and a device that is not a network card give
/// `false`.
pub(crate) fn stays_outside(output: Result<String, String>, sys: &Path) -> bool {
    let Ok(text) = output else {
        return false;
    };
    let line = text.lines().next().unwrap_or("");
    let first = line.split_whitespace().next();
    first.is_some_and(is_exact_route)
        && device_of(line).is_some_and(|dev| is_network_card(sys, dev))
}

fn is_exact_route(word: &str) -> bool {
    !WIDE_ROUTES.contains(&word) && is_address_or_prefix(word)
}

/// The name after `dev` in a line of the output of `ip`.
fn device_of(line: &str) -> Option<&str> {
    let mut words = line.split_whitespace();
    words.find(|w| *w == "dev")?;
    words.next()
}

/// A network card has the type 1 (Ethernet) and no `tun_flags` file. A tunnel device has another type, or a flags
/// file (a TAP device has the type 1 and the file). A name that is a path, or a file that cannot be read, gives `false`.
fn is_network_card(sys: &Path, dev: &str) -> bool {
    if dev.contains('/') || dev.contains("..") {
        return false;
    }
    let folder = sys.join("class/net").join(dev);
    let kind = std::fs::read_to_string(folder.join("type"));
    kind.is_ok_and(|k| k.trim() == "1") && !folder.join("tun_flags").exists()
}

fn is_address_or_prefix(word: &str) -> bool {
    let (address, length) = word.split_once('/').unwrap_or((word, "0"));
    address.parse::<IpAddr>().is_ok() && length.parse::<u8>().is_ok()
}

/// The places of the `ip` program; `PATH` is not searched, as the user can change it.
pub(crate) const IP_PATHS: [&str; 4] = ["/usr/sbin/ip", "/sbin/ip", "/usr/bin/ip", "/bin/ip"];

/// Whether the route to `client` is more exact than a route for all traffic and leaves through a network card.
/// `run` gets the arguments for `ip`.
pub(crate) fn route_is_outside(
    client: IpAddr,
    sys: &Path,
    run: impl FnOnce(&[String]) -> Result<String, String>,
) -> bool {
    let args = ["route", "get", "fibmatch", &client.to_string()].map(String::from);
    stays_outside(run(&args), sys)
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
