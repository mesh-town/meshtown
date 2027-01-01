//! The protection of the VPN apps' traffic on Linux: while the tunnel is down and the record stands, nothing
//! leaves the machine except to the local networks and for name and address lookup. The rules live in a table
//! of their own (`inet meshtown`) with one chain on the output hook. Other tables stay as they are. The text of
//! the table and the reading of the answer of `nft` are plain functions, so tests run on any system.

use std::net::IpAddr;
use std::sync::Mutex;

use crate::tunnel::service::fence::local_networks;
use crate::tunnel::service::hold::Hold;
#[cfg(any(target_os = "linux", all(test, target_os = "macos")))]
use crate::tunnel::service::unix::timed::Ran;
use service::ROOT_RULE;

#[cfg(target_os = "linux")]
#[path = "wall_sys.rs"]
mod sys;

/// The DNS servers of the system.
#[path = "resolvers.rs"]
mod resolvers;

/// The rule that lets the service out: its cgroup, or every root process.
#[path = "wall_service.rs"]
mod service;

/// The look at those servers while the wall stands.
#[path = "wall_watch.rs"]
mod watch;

/// The device of the hold tunnel: the programs off the list leave through it while the wall stands.
pub(crate) const HOLD_TUN: &str = "mthold0";

/// What `nft` said: the exit code (none: a signal ended it) and the text of its error stream.
#[derive(Debug)]
pub(super) struct Reply {
    pub(super) code: Option<i32>,
    pub(super) stderr: String,
}

/// The shown hint when the program `nft` does not exist.
const INSTALL_HINT: &str =
    "Install nftables: the command nft is missing, so the protection cannot hold the network closed";

/// The set of the local networks of one family, as the text of an address match.
fn networks(v6: bool) -> String {
    let list: Vec<String> = local_networks()
        .into_iter()
        .filter(|(addr, _)| addr.is_ipv6() == v6)
        .map(|(addr, len)| format!("{addr}/{len}"))
        .collect();
    list.join(", ")
}

/// The permits for name lookups: two rules (TCP and UDP) per server, or for any address when they are unknown
/// (`None`, or an empty list).
fn dns_rules(dns: Option<&[IpAddr]>) -> Vec<String> {
    let to = |target: String| {
        [
            format!("{target}tcp dport 53 accept"),
            format!("{target}udp dport 53 accept"),
        ]
    };
    match dns.filter(|servers| !servers.is_empty()) {
        None => to(String::new()).to_vec(),
        Some(servers) => servers.iter().flat_map(|ip| to(daddr(ip))).collect(),
    }
}

/// The address match of one server, with the space that follows it.
fn daddr(ip: &IpAddr) -> String {
    let family = if ip.is_ipv6() { "ip6" } else { "ip" };
    format!("{family} daddr {ip} ")
}

/// The rule of this process that lets the service out (chosen once).
static CHOSEN: Mutex<Option<String>> = Mutex::new(None);

/// The rules of the chain, one per line; the last one blocks all that no rule let through. `rule` lets the
/// service out.
fn chain_rules(hold: &Hold, dns: Option<&[IpAddr]>, rule: &str) -> Vec<String> {
    let mut rules = vec![
        "oifname \"lo\" accept".to_string(),
        format!("ip daddr {{ {} }} accept", networks(false)),
        format!("ip6 daddr {{ {} }} accept", networks(true)),
    ];
    rules.extend(dns_rules(dns));
    rules.push("udp sport { 67, 68 } udp dport { 67, 68 } accept".to_string());
    rules.push("udp sport { 546, 547 } udp dport { 546, 547 } accept".to_string());
    if !hold.apps.is_empty() {
        rules.push(format!("oifname \"{HOLD_TUN}\" accept"));
        rules.push(rule.to_string());
    }
    rules.push("drop".to_string());
    rules
}

/// The text for `nft -f -`: it creates the table if it is missing, deletes it and makes it again, so the swap
/// is one transaction and the network is never open between the old rules and the new ones.
pub(super) fn table_text(hold: &Hold, dns: Option<&[IpAddr]>) -> String {
    table_text_with(hold, dns, &rule_for(hold, &CHOSEN))
}

/// The rule that stands in the table for `hold`: no rule is needed when the wall covers all apps.
fn rule_for(hold: &Hold, chosen: &Mutex<Option<String>>) -> String {
    match hold.apps.is_empty() {
        true => ROOT_RULE.to_string(),
        false => service::current(chosen),
    }
}

/// The text of the table with `rule` as the permit of the service.
fn table_text_with(hold: &Hold, dns: Option<&[IpAddr]>, rule: &str) -> String {
    let mut lines = vec![
        "table inet meshtown".to_string(),
        "delete table inet meshtown".to_string(),
        "table inet meshtown {".to_string(),
        "  chain out {".to_string(),
        "    type filter hook output priority 0; policy accept;".to_string(),
    ];
    lines.extend(
        chain_rules(hold, dns, rule)
            .into_iter()
            .map(|r| format!("    {r}")),
    );
    lines.extend(["  }".to_string(), "}".to_string()]);
    lines.join("\n") + "\n"
}

/// A run of `nft` as a reply. Only a missing program keeps the kind `NotFound`: `open` takes that kind as proof
/// that the network is open, so a late answer must not have it.
#[cfg(any(target_os = "linux", all(test, target_os = "macos")))]
fn nft_reply(ran: anyhow::Result<Ran>) -> std::io::Result<Reply> {
    use std::io::{Error, ErrorKind};
    match ran {
        Ok(Ran { code, stderr, .. }) => Ok(Reply { code, stderr }),
        Err(e) => match e.downcast_ref::<Error>().map(Error::kind) {
            Some(ErrorKind::NotFound) => Err(Error::new(ErrorKind::NotFound, format!("{e:#}"))),
            _ => Err(Error::other(format!("{e:#}"))),
        },
    }
}

/// The answer to `close`: only an exit with code 0 is success.
pub(super) fn close_result(reply: std::io::Result<Reply>) -> anyhow::Result<()> {
    match reply {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => anyhow::bail!(INSTALL_HINT),
        Err(e) => anyhow::bail!("cannot run nft: {e}"),
        Ok(r) if r.code == Some(0) => Ok(()),
        Ok(r) => anyhow::bail!("nft failed ({:?}): {}", r.code, r.stderr.trim()),
    }
}

/// The answer to `open`: no table (or no `nft` to have made one) means the network is open already.
pub(super) fn open_result(reply: std::io::Result<Reply>) -> anyhow::Result<()> {
    match reply {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Ok(r) if r.stderr.contains("No such file or directory") => Ok(()),
        other => close_result(other),
    }
}

/// Puts the table in place for `hold` with `run` (arguments, text for the input); `dns` are the servers of the system.
pub(super) fn close_with<F>(run: F, hold: &Hold, dns: Option<&[IpAddr]>) -> anyhow::Result<()>
where
    F: FnMut(&[&str], Option<&str>) -> std::io::Result<Reply>,
{
    load_choosing(run, hold, dns, &CHOSEN)
}

/// Loads the table with the rule in `chosen`. When `nft` refuses a cgroup rule, the choice becomes the root rule
/// for good and the table loads again; the answer of the second load is the result.
fn load_choosing<F>(
    mut run: F,
    hold: &Hold,
    dns: Option<&[IpAddr]>,
    chosen: &Mutex<Option<String>>,
) -> anyhow::Result<()>
where
    F: FnMut(&[&str], Option<&str>) -> std::io::Result<Reply>,
{
    let rule = rule_for(hold, chosen);
    let first = run(&["-f", "-"], Some(&table_text_with(hold, dns, &rule)));
    let refused = matches!(&first, Ok(Reply { code: Some(c), .. }) if *c != 0);
    if !refused || rule == ROOT_RULE {
        return close_result(first);
    }
    let cause = close_result(first).err();
    let second = close_result(run(
        &["-f", "-"],
        Some(&table_text_with(hold, dns, ROOT_RULE)),
    ));
    if second.is_ok() {
        service::set(chosen, ROOT_RULE);
        if let Some(e) = cause {
            tracing::warn!(
                "nft did not accept the cgroup rule, so the protection does not block programs that run as root: {e:#}"
            );
        }
    }
    second
}

/// Takes the table away with `run`.
pub(super) fn open_with<F>(run: F) -> anyhow::Result<()>
where
    F: FnOnce(&[&str], Option<&str>) -> std::io::Result<Reply>,
{
    open_result(run(&["delete", "table", "inet", "meshtown"], None))
}

#[cfg(target_os = "linux")]
pub(crate) fn close(hold: &Hold) -> anyhow::Result<()> {
    let dns = resolvers::system_servers();
    let load = |h: &Hold, d: Option<&[IpAddr]>| close_with(sys::nft, h, d);
    watch::close_noted(&watch::STANDING, hold, dns.as_deref(), load)?;
    watch::start_ticker();
    Ok(())
}

#[cfg(target_os = "linux")]
pub(crate) fn open() -> anyhow::Result<()> {
    watch::open_noted(&watch::STANDING, || open_with(sys::nft))
}

#[cfg(test)]
#[path = "wall_tests.rs"]
mod tests;
