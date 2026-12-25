//! Putting the DNS back. tun2proxy changes it while the tunnel is up and puts it back on a clean exit; after a
//! crash only the copy in the state file is left. macOS keeps the servers per network service, Linux in
//! `/etc/resolv.conf`; on Windows the DNS lives on the tunnel's own adapter and goes away with it.

use super::state::DnsBackup;

/// The gateway of the tunnel, which tun2proxy writes as the DNS server of the tunnel (`tun2proxy::TUN_GATEWAY`; a
/// test holds the two equal). Linux uses an address no home network has; macOS keeps the upstream one.
#[cfg(any(target_os = "linux", target_os = "macos", test))]
pub(crate) const TUN_GATEWAY: &str = if cfg!(target_os = "linux") {
    "192.0.2.34"
} else {
    "10.0.0.1"
};

/// The gateway of the tunnels of the versions before the change of address. A file that still names it after an
/// update can be the leftover of such a tunnel; with a live hold device it is a real router.
#[cfg(any(target_os = "linux", test))]
pub(crate) const OLD_GATEWAY: &str = "10.0.0.1";

/// The DNS settings now.
pub(crate) fn backup() -> DnsBackup {
    os::backup()
}

/// Puts the recorded settings back; an error names what could not be done.
pub(crate) fn restore(saved: &DnsBackup) -> std::io::Result<()> {
    match saved {
        DnsBackup::None => Ok(()),
        other => os::restore(other),
    }
}

/// Whether `ip` is `gateway`.
#[cfg(any(target_os = "linux", test))]
pub(crate) fn is_gateway(ip: &std::net::IpAddr, gateway: &str) -> bool {
    ip.to_string() == gateway
}

/// Whether `target` is a file that systemd-resolved writes itself.
#[cfg(any(target_os = "linux", test))]
pub(crate) fn resolved_owns(target: &std::path::Path) -> bool {
    target.starts_with("/run/systemd/resolve")
}

/// systemd stops a unit that starts more than five times in ten seconds, so two restarts keep this gap.
#[cfg(any(target_os = "linux", test))]
pub(crate) const RESTART_GAP: std::time::Duration = std::time::Duration::from_secs(15);

/// Whether a restart is allowed at `now`, given the time of the last one.
#[cfg(any(target_os = "linux", test))]
pub(crate) fn restart_due(last: Option<std::time::Instant>, now: std::time::Instant) -> bool {
    last.is_none_or(|t| now.duration_since(t) >= RESTART_GAP)
}

/// Runs `restart` after `put`, whatever `put` gives, and returns the answer of `put`.
#[cfg(any(target_os = "linux", test))]
pub(crate) fn put_then_restart(
    put: impl FnOnce() -> std::io::Result<()>,
    restart: impl FnOnce(),
) -> std::io::Result<()> {
    let done = put();
    restart();
    done
}

/// Whether the resolver file has a `nameserver` line for `gateway`.
#[cfg(any(target_os = "linux", test))]
pub(crate) fn points_at(resolv_conf: &str, gateway: &str) -> bool {
    resolv_conf
        .lines()
        .any(|l| l.split_whitespace().collect::<Vec<_>>() == ["nameserver", gateway])
}

/// Whether the resolver file still points at the tunnel.
#[cfg(any(target_os = "linux", test))]
pub(crate) fn points_at_tunnel(resolv_conf: &str) -> bool {
    points_at(resolv_conf, TUN_GATEWAY)
}

/// Whether the file may be put back over: it points at the tunnel, or it is exactly the file an older version
/// wrote, `nameserver 10.0.0.1` and nothing else (tproxy-config writes only that line), and its tunnel can have
/// died and left it. Any other file with that address, one with a comment or a `search` line, is the system's own
/// and stays. A system file of that one line cannot be told from the leftover; the put-back replaces it.
#[cfg(any(target_os = "linux", test))]
pub(crate) fn put_back_over(resolv_conf: &str, gateway: &str) -> bool {
    points_at(resolv_conf, gateway) || resolv_conf == format!("nameserver {OLD_GATEWAY}\n")
}

/// The arguments of `umount` for `path`: the lazy mode detaches the mount even when a program holds the file open.
#[cfg(any(target_os = "linux", test))]
pub(crate) fn umount_args(path: &str) -> [&str; 2] {
    ["-l", path]
}

/// Puts `text` into the file `path` when the file still belongs to the tunnel (see `put_back_over`). `umount`
/// runs once when it does, and the file is read again, because the file under a bind mount shows through. The
/// lazy `umount` detaches the mount even when a program has the file open.
#[cfg(any(target_os = "linux", test))]
pub(crate) fn put_copy_at(
    path: &std::path::Path,
    text: &str,
    gateway: &str,
    umount: impl FnOnce(),
) -> std::io::Result<()> {
    let ours = || put_back_over(&std::fs::read_to_string(path).unwrap_or_default(), gateway);
    if !ours() {
        return Ok(());
    }
    umount();
    if !ours() {
        return Ok(());
    }
    std::fs::write(path, text)
}

/// Whether a recorded entry may be applied: the service name is passed as an argument, so it cannot look like an
/// option, and every server must be an IP address.
#[cfg(any(target_os = "macos", test))]
pub(crate) fn entry_acceptable(s: &super::state::ServiceDns) -> bool {
    let name_ok = !s.service.is_empty() && !s.service.starts_with('-');
    name_ok
        && s.servers
            .iter()
            .all(|a| a.parse::<std::net::IpAddr>().is_ok())
}

/// The network service names in the output of `networksetup -listallnetworkservices`: the first line is a note,
/// a service that is switched off starts with an asterisk.
#[cfg(any(target_os = "macos", test))]
pub(crate) fn parse_services(text: &str) -> Vec<String> {
    text.lines()
        .skip(1)
        .filter(|l| !l.is_empty() && !l.starts_with('*'))
        .map(str::to_string)
        .collect()
}

/// The servers in the output of `networksetup -getdnsservers`: addresses, one per line, or a sentence.
#[cfg(any(target_os = "macos", test))]
pub(crate) fn parse_servers(text: &str) -> Vec<String> {
    let addrs = text.lines().map(str::trim);
    addrs
        .filter(|l| l.parse::<std::net::IpAddr>().is_ok())
        .map(str::to_string)
        .collect()
}

#[cfg(target_os = "macos")]
mod os {
    use std::process::Command;

    use super::{parse_servers, parse_services};
    use crate::tunnel::state::{DnsBackup, ServiceDns};

    fn networksetup(args: &[&str]) -> std::io::Result<String> {
        let out = Command::new("/usr/sbin/networksetup").args(args).output()?;
        if !out.status.success() {
            return Err(std::io::Error::other(format!(
                "networksetup {} failed",
                args[0]
            )));
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    pub(super) fn backup() -> DnsBackup {
        let listed = networksetup(&["-listallnetworkservices"]).unwrap_or_default();
        let services = parse_services(&listed).into_iter().map(|service| {
            let text = networksetup(&["-getdnsservers", &service]).unwrap_or_default();
            ServiceDns {
                servers: parse_servers(&text),
                service,
            }
        });
        DnsBackup::Services(services.collect())
    }

    pub(super) fn restore(saved: &DnsBackup) -> std::io::Result<()> {
        let DnsBackup::Services(services) = saved else {
            return Ok(());
        };
        let failed: Vec<&str> = services
            .iter()
            .filter(|s| set_servers(s).is_err())
            .map(|s| s.service.as_str())
            .collect();
        let _ = Command::new("/usr/bin/dscacheutil")
            .arg("-flushcache")
            .status();
        match failed.is_empty() {
            true => Ok(()),
            false => Err(std::io::Error::other(format!(
                "DNS not restored for: {}",
                failed.join(", ")
            ))),
        }
    }

    /// The entry comes from a file: it is checked first and passed as arguments, never through a shell.
    fn set_servers(s: &ServiceDns) -> std::io::Result<()> {
        if !super::entry_acceptable(s) {
            return Err(std::io::Error::other("refused service entry"));
        }
        let mut args = vec!["-setdnsservers", s.service.as_str()];
        match s.servers.is_empty() {
            true => args.push("Empty"),
            false => args.extend(s.servers.iter().map(String::as_str)),
        }
        networksetup(&args).map(|_| ())
    }
}

#[cfg(target_os = "linux")]
mod os {
    use super::{resolved_owns, restart_due, TUN_GATEWAY};
    use crate::tunnel::state::DnsBackup;
    use std::sync::Mutex;
    use std::time::Instant;

    const RESOLV_CONF: &str = "/etc/resolv.conf";

    pub(super) fn backup() -> DnsBackup {
        match std::fs::read(RESOLV_CONF) {
            Ok(bytes) => DnsBackup::ResolvConf(String::from_utf8_lossy(&bytes).into_owned()),
            Err(_) => DnsBackup::None,
        }
    }

    /// tun2proxy pins its own file over `/etc/resolv.conf` with a bind mount or writes into it; the copy is put
    /// back only if the file still points at the tunnel, so that a later change by the system stays.
    /// systemd-resolved cannot replace its file under the mount, so it is restarted to write the file again.
    pub(super) fn restore(saved: &DnsBackup) -> std::io::Result<()> {
        let DnsBackup::ResolvConf(text) = saved else {
            return Ok(());
        };
        super::put_then_restart(|| put_copy(text), restart_resolved)
    }

    fn put_copy(text: &str) -> std::io::Result<()> {
        let umount = || {
            let _ = std::process::Command::new("umount")
                .args(super::umount_args(RESOLV_CONF))
                .status();
        };
        super::put_copy_at(std::path::Path::new(RESOLV_CONF), text, TUN_GATEWAY, umount)
    }

    static LAST_RESTART: Mutex<Option<Instant>> = Mutex::new(None);

    /// The result of the command does not change the answer of `restore`; only a failed start is logged.
    /// A restart less than `RESTART_GAP` after the last one is skipped, because systemd stops a unit that starts
    /// more than five times in ten seconds.
    fn restart_resolved() {
        let Ok(target) = std::fs::canonicalize(RESOLV_CONF) else {
            return;
        };
        if !resolved_owns(&target) {
            return;
        }
        let now = Instant::now();
        let mut last = LAST_RESTART.lock().unwrap_or_else(|e| e.into_inner());
        if !restart_due(*last, now) {
            tracing::debug!("systemd-resolved restart skipped: the last one is too recent");
            return;
        }
        *last = Some(now);
        drop(last);
        let args = ["--no-block", "try-restart", "systemd-resolved.service"];
        let started = crate::tunnel::service::unix::systemctl::systemctl(&args);
        if let Err(e) = started {
            tracing::warn!("cannot restart systemd-resolved: {e:#}");
        }
    }
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
mod os {
    use crate::tunnel::state::DnsBackup;

    pub(super) fn backup() -> DnsBackup {
        DnsBackup::None
    }

    pub(super) fn restore(_saved: &DnsBackup) -> std::io::Result<()> {
        Ok(())
    }
}
