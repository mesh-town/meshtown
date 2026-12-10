//! Linux: the `nftables` wall, the hold and the saved DNS around the tunnel. The files are in `unix_files`; the
//! parts that call the wall are in `linux_hold`.

use std::path::Path;
use std::sync::atomic::AtomicBool;

use super::unix_files::{
    erase_mark, put_back, read_file, restore_in, Memo, DNS_FILE, START_GATE, TUNNEL_STARTED,
};
use crate::tunnel::dns;
use crate::tunnel::service::hold::Hold;
use crate::tunnel::service::proto::{DATA, HOLD_TUN_FILE};
use crate::tunnel::state::DnsBackup;

#[cfg(target_os = "linux")]
pub(super) use super::linux_hold::{open_wall, rehold, remember, restore, wall};
#[cfg(target_os = "linux")]
pub(super) use super::routes_up::through_tunnel;
#[cfg(target_os = "linux")]
pub(super) use super::unix_files::store;

/// What the system shows once `saved` was put back. The file `resolv.conf` that no longer points at the tunnel
/// is as good as the copy: the system owns it again, so the copy is no longer needed.
pub(in crate::tunnel::service) fn settled(saved: &DnsBackup, now: DnsBackup) -> DnsBackup {
    match &now {
        DnsBackup::ResolvConf(text) if !dns::points_at_tunnel(text) => saved.clone(),
        _ => now,
    }
}

/// `restore` on the data directory `dir`: the DNS is put back with `put` and the file goes once `now` shows it;
/// a hold on record shuts the wall again with `close`, for all programs when the service is stopping.
pub(super) fn restore_at(
    dir: &Path,
    memo: Memo,
    reclose: bool,
    (put, now): (
        impl FnOnce(&DnsBackup) -> std::io::Result<()>,
        impl FnOnce() -> DnsBackup,
    ),
    close: impl FnOnce(&Hold) -> anyhow::Result<()>,
) {
    let saved = memo.dns.clone();
    restore_in(dir, memo, reclose, (put, || settled(&saved, now())), close);
}

/// At the start of the service: the record of the hold tunnel goes at once. A DNS file left by a service that
/// died is put back once, if no tunnel has started; the file goes when the system shows the copy, and stays
/// otherwise, for the next start of the service. A file that cannot be read goes.
pub(crate) fn restore_stale_dns() {
    stale_in(Path::new(DATA), dns::restore, dns::backup, &TUNNEL_STARTED);
}

/// `restore_stale_dns` on the data directory `dir`, with the DNS as `put` and `now`.
pub(super) fn stale_in(
    dir: &Path,
    put: impl FnOnce(&DnsBackup) -> std::io::Result<()>,
    now: impl FnOnce() -> DnsBackup,
    started: &AtomicBool,
) {
    erase_mark(&dir.join(HOLD_TUN_FILE));
    let path = dir.join(DNS_FILE);
    let _gate = START_GATE.lock().unwrap_or_else(|e| e.into_inner());
    if !path.exists() || started.load(std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    let Some(saved) = read_file::<DnsBackup>(&path) else {
        let _ = std::fs::remove_file(&path);
        return;
    };
    put_back(&path, &saved, put, || settled(&saved, now()));
}

/// Shuts the wall with `wall`. With programs on the list the hold tunnel starts after it (its device is let out
/// by the wall); without them it stops, as the wall for all programs blocks its way out. A wall that fails
/// leaves the hold tunnel as it is.
pub(super) fn close_with(
    hold: &Hold,
    wall: impl FnOnce(&Hold) -> anyhow::Result<()>,
    start: impl FnOnce(&Hold),
    stop: impl FnOnce() -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    wall(hold)?;
    if hold.apps.is_empty() {
        if let Err(e) = stop() {
            tracing::warn!("cannot stop the hold tunnel: {e:#}");
        }
        return Ok(());
    }
    start(hold);
    Ok(())
}

/// Stops the hold tunnel, then takes the wall away; a hold tunnel that does not stop leaves the wall shut.
pub(super) fn open_with(
    stop: impl FnOnce() -> anyhow::Result<()>,
    wall_open: impl FnOnce() -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    stop()?;
    wall_open()
}

/// Stops the hold tunnel of the service before the tunnel of the node starts; none running is fine.
#[cfg(target_os = "linux")]
pub(crate) fn stop_held() -> anyhow::Result<()> {
    crate::tunnel::service::unix::held::stop()
}

/// Off Linux the module only builds for its tests: no hold tunnel to stop.
#[cfg(not(target_os = "linux"))]
pub(crate) fn stop_held() -> anyhow::Result<()> {
    Ok(())
}

/// `tun2proxy` leaves the default route as it is on Linux: nothing to put back after a service that died.
pub(crate) fn restore_default_route() {}

/// The tunnel's routes are two halves of the address space, so a network change cannot take the default
/// route from it: nothing to move.
pub(super) fn reclaim_default() -> bool {
    false
}

/// Nothing to check after the tunnel.
pub(super) fn ensure_default() {}

#[cfg(test)]
#[path = "linux_tests.rs"]
mod tests;
