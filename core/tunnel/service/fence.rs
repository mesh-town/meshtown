//! The rules of the protection: what the filters of the system say, as plain data. A permit always outweighs
//! a block, so what is let through stays let through whatever else is blocked.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use super::hold::Hold;
use super::policy::is_local_file;
use super::scan::same_spelling;

/// The address of the tunnel's device on Windows (a copy of `TUN_IPV4` of the copy of tun2proxy, which sets
/// it): a program whose connection leaves from it goes into the tunnel.
const TUN_IPV4_ADDR: Ipv4Addr = Ipv4Addr::new(10, 0, 0, 33);

/// How the record is written when the scanner finds a program.
pub(crate) type Record = Box<dyn Fn(&Hold) -> anyhow::Result<()> + Send>;

pub(super) const PERMIT_WEIGHT: u8 = 12;
pub(super) const BLOCK_WEIGHT: u8 = 4;

/// One thing a connection must match; a rule matches when all of its conditions do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Cond {
    /// The program with this full path.
    App(String),
    /// The remote address within the network (address, prefix length).
    Remote(IpAddr, u8),
    RemotePort(u16),
    LocalPort(u16),
    /// The local address, IPv4 only.
    Local(Ipv4Addr),
    Udp,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Rule {
    pub(crate) permit: bool,
    pub(crate) weight: u8,
    pub(crate) conds: Vec<Cond>,
}

impl Rule {
    fn permit(conds: Vec<Cond>) -> Self {
        Self {
            permit: true,
            weight: PERMIT_WEIGHT,
            conds,
        }
    }

    fn block(conds: Vec<Cond>) -> Self {
        Self {
            permit: false,
            weight: BLOCK_WEIGHT,
            conds,
        }
    }

    /// Whether the rule works for connections over IPv4 and over IPv6.
    pub(crate) fn families(&self) -> (bool, bool) {
        let family = |c: &Cond| match c {
            Cond::Remote(IpAddr::V4(_), _) | Cond::Local(_) => Some((true, false)),
            Cond::Remote(IpAddr::V6(_), _) => Some((false, true)),
            _ => None,
        };
        self.conds.iter().find_map(family).unwrap_or((true, true))
    }
}

/// The networks that stay reachable: this machine and the local networks.
pub(crate) fn local_networks() -> Vec<(IpAddr, u8)> {
    let v4 = |a, b, c, d, len| (IpAddr::V4(Ipv4Addr::new(a, b, c, d)), len);
    let v6 = |first: u16, len| (IpAddr::V6(Ipv6Addr::new(first, 0, 0, 0, 0, 0, 0, 0)), len);
    vec![
        v4(127, 0, 0, 0, 8),
        v4(10, 0, 0, 0, 8),
        v4(172, 16, 0, 0, 12),
        v4(192, 168, 0, 0, 16),
        v4(169, 254, 0, 0, 16),
        v4(224, 0, 0, 0, 4),
        v4(255, 255, 255, 255, 32),
        (IpAddr::V6(Ipv6Addr::LOCALHOST), 128),
        v6(0xfe80, 10),
        v6(0xfc00, 7),
        v6(0xff00, 8),
    ]
}

/// The paths to block when programs are chosen: full paths of the list and the ones found, without `own_exe`.
/// The system opens each path to make its filter, so only files on this computer pass.
fn chosen_paths(hold: &Hold, own_exe: &str) -> Vec<String> {
    let own = same_spelling(own_exe);
    let listed = hold
        .apps
        .iter()
        .filter(|a| a.contains('\\') || a.contains('/'));
    let mut paths: Vec<String> = Vec::new();
    for path in listed.chain(&hold.paths) {
        let spelled = same_spelling(path);
        if !is_local_file(&spelled) {
            tracing::warn!(
                "a program is not on a disk of this computer, it stays unfenced: {path:?}"
            );
            continue;
        }
        if spelled != own && !paths.contains(&spelled) {
            paths.push(spelled);
        }
    }
    paths
}

/// The rules for `hold`: `own_exe` is the service's own program, `tun` the address of the tunnel's device.
pub(crate) fn rules(hold: &Hold, own_exe: &str, tun: Ipv4Addr) -> Vec<Rule> {
    let nets = local_networks().into_iter();
    let mut rules: Vec<Rule> = nets
        .map(|(ip, len)| Rule::permit(vec![Cond::Remote(ip, len)]))
        .collect();
    rules.push(Rule::permit(vec![Cond::Local(tun)]));
    if hold.apps.is_empty() {
        rules.extend(all_apps(own_exe));
        return rules;
    }
    rules.extend(block_paths(&chosen_paths(hold, own_exe)));
    rules
}

/// The rules that keep the programs at `paths` offline.
pub(crate) fn block_paths(paths: &[String]) -> Vec<Rule> {
    let block = |path: &String| Rule::block(vec![Cond::App(path.clone())]);
    paths.iter().map(block).collect()
}

/// Everything but the service itself, DHCP and name lookups.
fn all_apps(own_exe: &str) -> Vec<Rule> {
    vec![
        Rule::permit(vec![Cond::App(own_exe.to_string())]),
        Rule::permit(vec![Cond::Udp, Cond::LocalPort(68), Cond::RemotePort(67)]),
        Rule::permit(vec![Cond::RemotePort(53)]),
        Rule::block(Vec::new()),
    ]
}

/// The address of the tunnel's device as the protection expects it.
pub(crate) fn tun_address() -> Ipv4Addr {
    TUN_IPV4_ADDR
}

#[cfg(test)]
#[path = "fence_tests.rs"]
mod tests;
