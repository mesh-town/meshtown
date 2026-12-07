//! The protection of the VPN apps' traffic on Linux: while the tunnel is down and the record stands, nothing
//! leaves the machine except to the local networks and for name and address lookup. The rules live in a table
//! of their own (`inet meshtown`) with one chain on the output hook. Other tables stay as they are. The text of
//! the table and the reading of the answer of `nft` are plain functions, so tests run on any system.

use crate::tunnel::service::fence::local_networks;
use crate::tunnel::service::hold::Hold;

#[cfg(target_os = "linux")]
#[path = "wall_sys.rs"]
mod sys;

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

/// The rules of the chain, one per line; the last one blocks all that no rule let through.
fn chain_rules(hold: &Hold) -> Vec<String> {
    let mut rules = vec![
        "oifname \"lo\" accept".to_string(),
        format!("ip daddr {{ {} }} accept", networks(false)),
        format!("ip6 daddr {{ {} }} accept", networks(true)),
        "tcp dport 53 accept".to_string(),
        "udp dport 53 accept".to_string(),
        "udp dport { 67, 68, 546, 547 } accept".to_string(),
    ];
    if !hold.apps.is_empty() {
        rules.push(format!("oifname \"{HOLD_TUN}\" accept"));
        rules.push("meta skuid 0 accept".to_string());
    }
    rules.push("drop".to_string());
    rules
}

/// The text for `nft -f -`: it creates the table if it is missing, deletes it and makes it again, so the swap
/// is one transaction and the network is never open between the old rules and the new ones.
pub(super) fn table_text(hold: &Hold) -> String {
    let mut lines = vec![
        "table inet meshtown".to_string(),
        "delete table inet meshtown".to_string(),
        "table inet meshtown {".to_string(),
        "  chain out {".to_string(),
        "    type filter hook output priority 0; policy accept;".to_string(),
    ];
    lines.extend(chain_rules(hold).into_iter().map(|r| format!("    {r}")));
    lines.extend(["  }".to_string(), "}".to_string()]);
    lines.join("\n") + "\n"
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

/// Puts the table in place for `hold` with `run` (arguments, text for the input).
pub(super) fn close_with<F>(run: F, hold: &Hold) -> anyhow::Result<()>
where
    F: FnOnce(&[&str], Option<&str>) -> std::io::Result<Reply>,
{
    close_result(run(&["-f", "-"], Some(&table_text(hold))))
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
    close_with(sys::nft, hold)
}

#[cfg(target_os = "linux")]
pub(crate) fn open() -> anyhow::Result<()> {
    open_with(sys::nft)
}

#[cfg(test)]
#[path = "wall_tests.rs"]
mod tests;
