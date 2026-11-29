//! The DNS servers the system uses now, read from `scutil --dns`: the protection lets name lookups leave only to them.

use std::io::Read;
use std::net::IpAddr;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use anyhow::Context;

use crate::tunnel::service::fence::local_networks;

/// How long `scutil` may take to answer.
const WAIT: Duration = Duration::from_secs(2);

/// The servers named by the `nameserver[N] : address` lines of `scutil --dns`, without the ones on this
/// machine's local networks (those pass anyway), sorted and without repeats. None when no line is readable, or
/// when a server is a forwarder on this computer (a loopback address): the address it asks upstream is unknown.
pub(super) fn parse_resolvers(text: &str) -> Option<Vec<IpAddr>> {
    let found: Vec<IpAddr> = text.lines().filter_map(nameserver).collect();
    if found.is_empty() || found.iter().any(IpAddr::is_loopback) {
        return None;
    }
    let mut outside: Vec<IpAddr> = found.into_iter().filter(|ip| !is_local(*ip)).collect();
    outside.sort();
    outside.dedup();
    Some(outside)
}

/// The address of a `nameserver[N] : address` line, without a `%scope`; none for any other line.
fn nameserver(line: &str) -> Option<IpAddr> {
    let (key, value) = line.split_once(" : ")?;
    key.trim().starts_with("nameserver[").then_some(())?;
    value.trim().split('%').next()?.parse().ok()
}

/// Whether `ip` lies in one of the local networks.
fn is_local(ip: IpAddr) -> bool {
    local_networks()
        .into_iter()
        .any(|(net, len)| covers(net, len, ip))
}

/// Whether the network `net`/`len` contains `ip` (of the same family).
fn covers(net: IpAddr, len: u8, ip: IpAddr) -> bool {
    let (a, width) = bits(net);
    let shift = u32::from(width.saturating_sub(len));
    net.is_ipv4() == ip.is_ipv4() && a.checked_shr(shift) == bits(ip).0.checked_shr(shift)
}

/// The address as a number and the width of its family in bits.
fn bits(ip: IpAddr) -> (u128, u8) {
    match ip {
        IpAddr::V4(v4) => (u128::from(u32::from(v4)), 32),
        IpAddr::V6(v6) => (u128::from(v6), 128),
    }
}

/// The DNS servers of the system now; an error when `scutil` fails, does not answer in time, or names none.
/// Blocks for up to the wait.
pub(super) fn system_resolvers() -> anyhow::Result<Vec<IpAddr>> {
    resolvers_with("/usr/sbin/scutil", &["--dns"], WAIT)
}

/// `program` is run; one that is still running after `wait` is killed and is an error.
fn resolvers_with(program: &str, args: &[&str], wait: Duration) -> anyhow::Result<Vec<IpAddr>> {
    let text = output_within(program, args, wait)?;
    parse_resolvers(&text).context("the system names no DNS server")
}

fn output_within(program: &str, args: &[&str], wait: Duration) -> anyhow::Result<String> {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .with_context(|| format!("run {program}"))?;
    let mut pipe = child.stdout.take().context("no output pipe")?;
    let reader = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = pipe.read_to_string(&mut text);
        text
    });
    let status = wait_for(&mut child, wait);
    let text = reader.join().unwrap_or_default();
    anyhow::ensure!(status?, "{program} failed or did not answer in time");
    Ok(text)
}

/// Whether the child ended well within `wait`; a child still running then is killed and reaped.
fn wait_for(child: &mut std::process::Child, wait: Duration) -> anyhow::Result<bool> {
    let end = Instant::now() + wait;
    loop {
        if let Some(status) = child.try_wait().context("wait for the child")? {
            return Ok(status.success());
        }
        if Instant::now() >= end {
            let _ = child.kill();
            let _ = child.wait();
            return Ok(false);
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[cfg(test)]
#[path = "wall_dns_tests.rs"]
mod tests;
