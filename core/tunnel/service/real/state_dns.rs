//! The DNS in the dynamic store (`State:/Network/Service/<id>/DNS`). tun2proxy writes the tunnel's address there
//! when it starts and does not delete the key when it ends; after a crash the key keeps the address and the
//! system resolves nothing. Here such a key is given the servers of the lease (or removed).

use std::io::Write;
use std::net::IpAddr;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

use crate::tunnel::dns;
use crate::tunnel::state::DnsBackup;

use super::dns_copy::without_tunnel;
use super::macos::{START_GATE, TUNNEL_STARTED};
use super::TUN_GATEWAY;
const KEY_PREFIX: &str = "State:/Network/Service/";

/// What to do with one key.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Heal {
    Keep,
    Set(Vec<String>),
    Remove,
}

/// The decision for a key with `servers`, the lease of its interface being `lease`. A lease that itself hands out
/// the tunnel's address (a router on that address) makes the key genuine: it stays.
pub(super) fn plan(servers: &[String], lease: &[String]) -> Heal {
    let is_gateway = |s: &String| s == TUN_GATEWAY;
    if !servers.iter().any(is_gateway) || lease.iter().any(is_gateway) {
        return Heal::Keep;
    }
    match lease.is_empty() {
        true => Heal::Remove,
        false => Heal::Set(lease.to_vec()),
    }
}

/// The keys in the output of `scutil` `list`: a service id is letters, digits and dashes only.
pub(super) fn parse_keys(list: &str) -> Vec<String> {
    let keys = list.lines().filter_map(|l| l.split(" = ").nth(1));
    keys.map(str::trim)
        .filter(|k| key_acceptable(k))
        .map(str::to_string)
        .collect()
}

fn key_acceptable(key: &str) -> bool {
    let Some(id) = key
        .strip_prefix(KEY_PREFIX)
        .and_then(|r| r.strip_suffix("/DNS"))
    else {
        return false;
    };
    !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// The addresses of `ServerAddresses` in the output of `scutil` `show`.
pub(super) fn parse_servers(show: &str) -> Vec<String> {
    let after = show.lines().skip_while(|l| !l.contains("ServerAddresses"));
    let inside = after.skip(1).take_while(|l| l.trim() != "}");
    inside
        .filter_map(|l| l.split(" : ").nth(1))
        .filter_map(address)
        .collect()
}

fn address(text: &str) -> Option<String> {
    text.trim().parse::<IpAddr>().ok().map(|a| a.to_string())
}

/// `InterfaceName` in the output of `scutil` `show` of an `IPv4` key.
pub(super) fn parse_iface(show: &str) -> Option<String> {
    let line = show
        .lines()
        .find(|l| l.trim_start().starts_with("InterfaceName"))?;
    let name = line.split(" : ").nth(1)?.trim();
    let plain = !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric());
    plain.then(|| name.to_string())
}

/// The servers of `domain_name_server` in the output of `ipconfig getpacket`.
pub(super) fn parse_lease(packet: &str) -> Vec<String> {
    let line = packet.lines().find(|l| l.starts_with("domain_name_server"));
    let list = line
        .and_then(|l| l.split('{').nth(1))
        .and_then(|l| l.split('}').next());
    list.unwrap_or("").split(',').filter_map(address).collect()
}

/// Runs `scutil` with `input` on its stdin (no shell) and returns what it printed.
fn scutil(input: &str) -> std::io::Result<String> {
    let mut child = Command::new("/usr/sbin/scutil")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(input.as_bytes())?;
    }
    let out = child.wait_with_output()?;
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn lease_of(iface: &str) -> Vec<String> {
    let out = Command::new("/usr/sbin/ipconfig")
        .args(["getpacket", iface])
        .output();
    out.map(|o| parse_lease(&String::from_utf8_lossy(&o.stdout)))
        .unwrap_or_default()
}

fn heal_key(key: &str) -> std::io::Result<()> {
    let servers = parse_servers(&scutil(&format!("show {key}\n"))?);
    if plan(&servers, &[]) == Heal::Keep {
        return Ok(());
    }
    let ipv4 = key.replace("/DNS", "/IPv4");
    let iface = parse_iface(&scutil(&format!("show {ipv4}\n"))?);
    let lease = iface.map(|i| lease_of(&i)).unwrap_or_default();
    match heal_command(key, &plan(&servers, &lease)) {
        None => Ok(()),
        Some(input) => scutil(&input).map(drop),
    }
}

/// The input of `scutil` for `what` on `key`; none for a key that stays.
pub(super) fn heal_command(key: &str, what: &Heal) -> Option<String> {
    match what {
        Heal::Keep => None,
        Heal::Remove => Some(format!("remove {key}\n")),
        Heal::Set(own) => {
            let servers = own.join(" ");
            Some(format!(
                "d.init\nd.add ServerAddresses * {servers}\nset {key}\n"
            ))
        }
    }
}

/// Every DNS key that holds the tunnel's address gets the servers of its lease, or goes.
pub(in crate::tunnel::service) fn heal() -> std::io::Result<()> {
    let listed = scutil("list State:/Network/Service/[^/]+/DNS\n")?;
    let failed = parse_keys(&listed)
        .iter()
        .filter(|k| heal_key(k).is_err())
        .count();
    match failed {
        0 => Ok(()),
        n => Err(std::io::Error::other(format!("{n} DNS keys not healed"))),
    }
}

/// `heal` for the start of the service. A key left by a service that died is healed here too (until the tunnel
/// writes the key it sits on the lease's servers, as intended); a key the tunnel already writes is not: each key
/// is read and written under `START_GATE`, and the walk stops once `TUNNEL_STARTED` is up.
pub(in crate::tunnel::service) fn heal_at_start() -> std::io::Result<()> {
    let listed = scutil("list State:/Network/Service/[^/]+/DNS\n")?;
    heal_guarded(&parse_keys(&listed), &TUNNEL_STARTED, &START_GATE, heal_key)
}

/// Heals each of `keys` with `one`, each under `gate`, skipping the rest once `started` is raised.
pub(super) fn heal_guarded(
    keys: &[String],
    started: &AtomicBool,
    gate: &Mutex<()>,
    mut one: impl FnMut(&str) -> std::io::Result<()>,
) -> std::io::Result<()> {
    let mut failed = 0;
    for key in keys {
        let _held = gate.lock().unwrap_or_else(PoisonError::into_inner);
        if started.load(Ordering::SeqCst) {
            break;
        }
        failed += usize::from(one(key).is_err());
    }
    match failed {
        0 => Ok(()),
        n => Err(std::io::Error::other(format!("{n} DNS keys not healed"))),
    }
}

/// The start of the service: with no file `dns` and no tunnel started the keys are healed once with `heal`;
/// with a file `stale` puts it back and the keys are healed after it, unless a tunnel started meanwhile.
pub(in crate::tunnel::service) fn stale_start(
    has_file: bool,
    started: &AtomicBool,
    heal: impl FnOnce() -> std::io::Result<()>,
    stale: impl FnOnce(),
) {
    let up = || started.load(Ordering::SeqCst);
    if has_file || up() {
        stale();
    }
    if up() {
        return;
    }
    if let Err(e) = heal() {
        tracing::warn!("cannot heal the DNS keys: {e}");
    }
}

/// The saved DNS goes back, then the keys in the store are healed; a failed heal is only logged.
pub(in crate::tunnel::service) fn put_dns(saved: &DnsBackup) -> std::io::Result<()> {
    put_dns_with(saved, dns::restore, heal)
}

pub(super) fn put_dns_with(
    saved: &DnsBackup,
    restore: impl FnOnce(&DnsBackup) -> std::io::Result<()>,
    heal: impl FnOnce() -> std::io::Result<()>,
) -> std::io::Result<()> {
    let put = restore(saved);
    if let Err(e) = heal() {
        tracing::warn!("cannot heal the DNS keys: {e}");
    }
    put
}

/// The saved file, if it could be read, is put back; without it the keys are healed.
pub(in crate::tunnel::service) fn dns_back(
    saved: Option<DnsBackup>,
    put: impl FnOnce(&DnsBackup) -> std::io::Result<()>,
    heal: impl FnOnce() -> std::io::Result<()>,
) -> std::io::Result<()> {
    match saved {
        Some(dns) => put(&without_tunnel(dns)),
        None => heal(),
    }
}

#[cfg(test)]
#[path = "state_dns_tests.rs"]
mod tests;
