//! macOS: the `pf` anchor, the hold and the saved DNS as files in the service's data directory, the process by pid.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

use super::dns_copy::{covers, without_tunnel};
pub(super) use super::macos_hold::{rehold, stop_held, store, wall};
pub(crate) use super::stale_dns::restore_stale_dns;
use super::state_dns;
use crate::tunnel::dns;
use crate::tunnel::service::hold::Hold;
use crate::tunnel::service::mac;
use crate::tunnel::service::proto::DATA;
use crate::tunnel::state::{create_new, DnsBackup};

/// The name of the file with the DNS as it was before the tunnel.
pub(in crate::tunnel::service) const DNS_FILE: &str = "dns";

/// What is kept from before the tunnel until it ends.
pub(super) struct Memo {
    pub(super) dns: DnsBackup,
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

/// Held while `started` is raised and while a stale put-back (or a key heal) checks it and acts, so a tunnel
/// never starts between the check and the write.
pub(in crate::tunnel::service) static START_GATE: Mutex<()> = Mutex::new(());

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
    raise(started);
    if let Some(dns) = read_file::<DnsBackup>(path) {
        return without_tunnel(dns);
    }
    let dns = without_tunnel(system());
    if let Err(e) = write_file(path, &dns) {
        tracing::warn!("cannot save the DNS settings: {e}");
    }
    dns
}

/// Raises `started` under `START_GATE`.
fn raise(started: &AtomicBool) {
    let _gate = START_GATE.lock().unwrap_or_else(PoisonError::into_inner);
    started.store(true, Ordering::SeqCst);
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

/// The DNS `dns` is put back and the file `path` goes, but only once `read` (the system now) covers the copy;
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
    if covers(dns, &read()) {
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
pub(in crate::tunnel::service::real) fn read_file<T: serde::de::DeserializeOwned>(
    path: &Path,
) -> Option<T> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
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

#[cfg(test)]
#[path = "macos_tests.rs"]
pub(super) mod tests;
