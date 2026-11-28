//! macOS: the `pf` anchor, the hold and the saved DNS as files in the service's data directory, the process by pid.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use super::state_dns;
use crate::tunnel::dns;
use crate::tunnel::service::hold::Hold;
use crate::tunnel::service::mac;
use crate::tunnel::service::proto::{DATA, HOLD_TUN_FILE};
use crate::tunnel::state::{create_new, DnsBackup};

/// The name of the file with the DNS as it was before the tunnel.
pub(in crate::tunnel::service) const DNS_FILE: &str = "dns";
/// The name of the file with the hold.
const HOLD_FILE: &str = "hold";

/// What is kept from before the tunnel until it ends.
pub(super) struct Memo {
    dns: DnsBackup,
}

/// Before the tunnel: the DNS is copied into a file (a crash leaves it for the next start) and the wall is
/// opened, as the tunnel itself keeps the programs off the open network.
pub(super) fn remember() -> Memo {
    let memo = remember_in(Path::new(DATA), dns::backup, &TUNNEL_STARTED);
    if let Err(e) = mac::wall::open() {
        tracing::warn!("cannot open the wall: {e:#}");
    }
    memo
}

/// Raised when a tunnel starts: the background put-back of a stale DNS file then stops for good.
pub(in crate::tunnel::service) static TUNNEL_STARTED: AtomicBool = AtomicBool::new(false);

/// `remember` on `dir`, the system DNS being `system`.
fn remember_in(dir: &Path, system: impl FnOnce() -> DnsBackup, started: &AtomicBool) -> Memo {
    let dns = adopt_or_backup(&dir.join(DNS_FILE), system, started);
    Memo { dns }
}

/// The DNS from before the tunnel. A readable file `path` left by a service that
/// died is the DNS from before (the system now shows the DNS of the last tunnel): the copy is taken from it, the
/// file stays, and `started` is raised so that the background put-back leaves both alone. Otherwise the copy is
/// taken from `system` and saved in the file.
pub(in crate::tunnel::service) fn adopt_or_backup(
    path: &Path,
    system: impl FnOnce() -> DnsBackup,
    started: &AtomicBool,
) -> DnsBackup {
    started.store(true, Ordering::SeqCst);
    if let Some(dns) = read_file::<DnsBackup>(path) {
        return dns;
    }
    let dns = system();
    if let Err(e) = write_file(path, &dns) {
        tracing::warn!("cannot save the DNS settings: {e}");
    }
    dns
}

/// After the tunnel, however it ended: the DNS is put back and the file goes once the system shows the copy; a
/// hold on record shuts the wall again, for all programs when the service is stopping (`reclose` false): no hold tunnel will run to let the rest out.
pub(super) fn restore(memo: Memo, _failed: bool, reclose: bool) {
    restore_in(
        Path::new(DATA),
        memo,
        reclose,
        (state_dns::put_dns, dns::backup),
        mac::wall::close,
    );
}

/// The DNS `dns` is put back and the file `path` goes, but only once `read` (the system now) shows the same copy;
/// a failed or unconfirmed put leaves the file for the next start of the service.
pub(in crate::tunnel::service) fn put_back(
    path: &Path,
    dns: &DnsBackup,
    put: impl FnOnce(&DnsBackup) -> std::io::Result<()>,
    read: impl FnOnce() -> DnsBackup,
) {
    if let Err(e) = put(dns) {
        tracing::warn!("cannot put the DNS settings back: {e}");
        return;
    }
    if read() == *dns {
        let _ = std::fs::remove_file(path);
    }
}

/// `restore` on the data directory `dir`, with the DNS and the wall as `put` and `close`.
fn restore_in(
    dir: &Path,
    memo: Memo,
    reclose: bool,
    (put, read): (
        impl FnOnce(&DnsBackup) -> std::io::Result<()>,
        impl FnOnce() -> DnsBackup,
    ),
    close: impl FnOnce(&Hold) -> anyhow::Result<()>,
) {
    put_back(&dir.join(DNS_FILE), &memo.dns, put, read);
    let Some(hold) = store::read_in(dir) else {
        return;
    };
    // The service is stopping: the wall closes for all programs, as no hold tunnel will run to let the rest out.
    let hold = if reclose {
        hold
    } else {
        Hold {
            apps: Vec::new(),
            ..hold
        }
    };
    if let Err(e) = close(&hold) {
        tracing::warn!("cannot close the wall again: {e:#}");
    }
}

/// How often and for how long a stale DNS file is put back.
struct Retry {
    tries: u32,
    pause: Duration,
}

const STALE_RETRY: Retry = Retry {
    tries: 30,
    pause: Duration::from_secs(2),
};

/// At the start of the service: a DNS file left by a service that died is put back in the background, every
/// two seconds for a minute (the network may not be up yet after a reboot), and removed.
pub(crate) fn restore_stale_dns() {
    erase_mark(&Path::new(DATA).join(HOLD_TUN_FILE));
    let spawned = std::thread::Builder::new()
        .name("stale-dns".into())
        .spawn(|| {
            let dir = Path::new(DATA);
            let stale = || restore_stale_in(dir, dns::restore, STALE_RETRY, &TUNNEL_STARTED);
            state_dns::stale_start(
                dir.join(DNS_FILE).exists(),
                &TUNNEL_STARTED,
                state_dns::heal,
                stale,
            )
        });
    if let Err(e) = spawned {
        tracing::warn!("cannot start the DNS restore: {e}");
    }
}

/// The file `dns` of `dir`, if there: `put` it back until it works or `retry` runs out, then remove it. A file
/// that changed meanwhile, or a tunnel that started (`started`), takes it over: it is left alone.
fn restore_stale_in(
    dir: &Path,
    mut put: impl FnMut(&DnsBackup) -> std::io::Result<()>,
    retry: Retry,
    started: &AtomicBool,
) {
    let path = dir.join(DNS_FILE);
    let Ok(text) = std::fs::read_to_string(&path) else {
        return;
    };
    let Ok(saved) = serde_json::from_str::<DnsBackup>(&text) else {
        let _ = std::fs::remove_file(&path);
        return;
    };
    let same = || {
        !started.load(Ordering::SeqCst)
            && std::fs::read_to_string(&path).is_ok_and(|now| now == text)
    };
    for n in 1..=retry.tries {
        if !same() {
            return;
        }
        let put_back = put(&saved);
        if let Err(e) = &put_back {
            crate::node::output::say(
                "dns",
                format!("cannot put the DNS settings back (try {n}): {e}"),
            );
        }
        if (put_back.is_ok() || n == retry.tries) && same() {
            let _ = std::fs::remove_file(&path);
        }
        if put_back.is_ok() {
            return;
        }
        std::thread::sleep(retry.pause);
    }
}

/// A new file of `path` with `value` as JSON; the old one is removed first, a link is not followed.
pub(in crate::tunnel::service) fn write_file<T: serde::Serialize>(
    path: &Path,
    value: &T,
) -> std::io::Result<()> {
    use std::io::Write;
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    let json = serde_json::to_vec(value).map_err(std::io::Error::other)?;
    create_new(path)?.write_all(&json)
}

/// Records the device of the hold tunnel: the bare name, readable by the node.
pub(in crate::tunnel::service) fn write_mark(path: &Path, tun: &str) -> std::io::Result<()> {
    use std::io::Write;
    erase_mark(path);
    create_new(path)?.write_all(tun.as_bytes())
}

/// Removes the record of the hold tunnel's device; none is fine.
pub(in crate::tunnel::service) fn erase_mark(path: &Path) {
    let _ = std::fs::remove_file(path);
}

/// The value in the file; none if there is no file or it is not a value of this kind.
fn read_file<T: serde::de::DeserializeOwned>(path: &Path) -> Option<T> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

/// The `pf` anchor: shut with the record, opened without it.
pub(super) mod wall {
    use super::mac;
    use crate::tunnel::service::fence::Record;
    use crate::tunnel::service::hold::Hold;

    /// The record is written first: if the anchor cannot be loaded, the next start of the service tries again.
    pub(crate) fn arm(hold: &Hold, record: Record) -> anyhow::Result<()> {
        record(hold)?;
        mac::wall::close(hold)
    }

    pub(crate) fn lift(erase: impl FnOnce() -> anyhow::Result<()>) -> anyhow::Result<()> {
        mac::wall::open()?;
        erase()
    }
}

/// Stops the hold tunnel of the service before the tunnel of the node starts; none running is fine.
pub(super) fn stop_held() -> anyhow::Result<()> {
    mac::held::stop()
}

/// The start of the node's tunnel failed: the hold on record is kept up again (the tail of `restore`).
pub(super) fn rehold() {
    let Some(hold) = store::read() else {
        return;
    };
    if let Err(e) = mac::wall::close(&hold) {
        tracing::warn!("cannot close the wall again: {e:#}");
    }
}

/// The network changed under the tunnel: the default route goes back into it; true when it was moved.
pub(super) fn reclaim_default() -> bool {
    super::route::reclaim_default_route()
}

/// After the tunnel: `tproxy-config` gives the default route back through the old gateway, which a network
/// change may have made stale or absent.
pub(super) fn ensure_default() {
    super::route::restore_default_route();
}

/// The record of the protection: the file `hold` of the data directory.
pub(super) mod store {
    use std::path::Path;

    use super::{read_file, write_file, Hold, DATA, HOLD_FILE};

    pub(crate) fn write(hold: Option<&Hold>) -> anyhow::Result<()> {
        Ok(write_in(Path::new(DATA), hold)?)
    }

    /// The record; one that cannot be read is erased and counts as none.
    pub(crate) fn read() -> Option<Hold> {
        read_in(Path::new(DATA))
    }

    pub(super) fn write_in(dir: &Path, hold: Option<&Hold>) -> std::io::Result<()> {
        let path = dir.join(HOLD_FILE);
        match hold {
            Some(hold) => write_file(&path, hold),
            None => match std::fs::remove_file(&path) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            },
        }
    }

    pub(super) fn read_in(dir: &Path) -> Option<Hold> {
        let path = dir.join(HOLD_FILE);
        if !path.exists() {
            return None;
        }
        let decoded = read_file::<Hold>(&path);
        if decoded.is_none() {
            tracing::warn!("the record of the protection cannot be read; erased");
            let _ = std::fs::remove_file(&path);
        }
        decoded
    }
}

#[cfg(test)]
#[path = "macos_tests.rs"]
mod tests;
