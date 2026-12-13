//! The DNS servers of the system, as the wall needs them: the lines `nameserver <ip>` of `resolv.conf`.

use std::net::IpAddr;

use crate::tunnel::dns;
use crate::tunnel::state::DnsBackup;

/// The files with the servers: the resolver file, and the one with the servers `systemd-resolved` asks.
#[cfg(target_os = "linux")]
const FILES: [&str; 2] = ["/etc/resolv.conf", "/run/systemd/resolve/resolv.conf"];

/// The address of one `nameserver` line; the comment, the zone (`%iface`) and unusable text are dropped.
fn nameserver(line: &str) -> Option<IpAddr> {
    let code = line.split(['#', ';']).next().unwrap_or_default();
    let mut words = code.split_whitespace();
    let (key, value) = (words.next()?, words.next()?);
    let bare = value.split('%').next().unwrap_or_default();
    (key == "nameserver").then(|| bare.parse().ok())?
}

/// The servers named in the text of a `resolv.conf`, in order.
pub(super) fn parse_nameservers(text: &str) -> Vec<IpAddr> {
    text.lines().filter_map(nameserver).collect()
}

/// Adds each server of `servers` to `all` once.
fn push_new(all: &mut Vec<IpAddr>, servers: impl IntoIterator<Item = IpAddr>) {
    for ip in servers {
        if !all.contains(&ip) {
            all.push(ip);
        }
    }
}

/// The servers of all the texts, each once. While the tunnel is up (`tunnel_up`), a file that names only the
/// `gateway` of the tunnel is the file of the tunnel: that address is not a server. Any other address, the
/// gateway of an older version too, is a router. With the tunnel down, a router may own the gateway, so the file
/// counts. A file with other servers too is the system's own and stays.
/// No text at all (none could be read) or no server: `None`.
pub(super) fn merge(
    texts: &[Option<String>],
    tunnel_up: bool,
    gateway: &str,
) -> Option<Vec<IpAddr>> {
    let mut all: Vec<IpAddr> = Vec::new();
    for text in texts.iter().flatten() {
        let servers = parse_nameservers(text);
        let ours = tunnel_up
            && dns::points_at(text, gateway)
            && servers.iter().all(|s| dns::is_gateway(s, gateway));
        push_new(&mut all, servers.into_iter().filter(|_| !ours));
    }
    (!all.is_empty()).then_some(all)
}

/// The servers of the texts, with those of the saved system text. While the tunnel owns the files, only the saved
/// copy (`DnsBackup::ResolvConf`) still shows the real servers. The copy is always the system's own text, so its
/// servers count without the tunnel filter. Other kinds of copy add nothing.
pub(super) fn servers_with(
    texts: &[Option<String>],
    saved: Option<DnsBackup>,
    tunnel_up: bool,
    gateway: &str,
) -> Option<Vec<IpAddr>> {
    let mut all = merge(texts, tunnel_up, gateway).unwrap_or_default();
    if let Some(DnsBackup::ResolvConf(text)) = saved {
        push_new(&mut all, parse_nameservers(&text));
    }
    (!all.is_empty()).then_some(all)
}

/// The servers of the files `files` and of the saved copy in `dns_file`, or `None` when none shows any.
#[cfg(any(target_os = "linux", all(test, unix)))]
fn read_servers_in(
    files: &[&std::path::Path],
    dns_file: &std::path::Path,
    sys_net: &std::path::Path,
    gateway: &str,
) -> Option<Vec<IpAddr>> {
    let tunnel_up = sys_net.join(super::HOLD_TUN).exists();
    let texts: Vec<Option<String>> = files
        .iter()
        .map(|f| std::fs::read_to_string(f).ok())
        .collect();
    let saved = crate::tunnel::service::real::unix_files::read_file::<DnsBackup>(dns_file);
    servers_with(&texts, saved, tunnel_up, gateway)
}

/// The servers of the system, or `None` when no file shows any.
#[cfg(target_os = "linux")]
pub(super) fn read_servers() -> Option<Vec<IpAddr>> {
    use crate::tunnel::service::real::unix_files::DNS_FILE;
    let data = std::path::Path::new(crate::tunnel::service::proto::DATA);
    read_servers_in(
        &FILES.map(std::path::Path::new),
        &data.join(DNS_FILE),
        std::path::Path::new("/sys/class/net"),
        dns::TUN_GATEWAY,
    )
}

/// The servers of the system, or `None` (with a warning) when no file shows any.
#[cfg(target_os = "linux")]
pub(super) fn system_servers() -> Option<Vec<IpAddr>> {
    let servers = read_servers();
    if servers.is_none() {
        tracing::warn!(
            "cannot read the DNS servers of the system; name lookups may go to any address"
        );
    }
    servers
}

#[cfg(test)]
#[path = "resolvers_tests.rs"]
mod tests;
