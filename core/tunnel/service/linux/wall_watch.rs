//! The upkeep of the wall while it stands: the DNS servers of the system change with the network. A timer reads
//! them again and loads the table anew when its text changed. The record of what stands is guarded by one lock,
//! so a look never loads a table after `open` took it away.

use std::net::IpAddr;
use std::sync::{Mutex, MutexGuard};
#[cfg(target_os = "linux")]
use std::time::{Duration, Instant};

use super::table_text;
use crate::tunnel::service::hold::Hold;

/// What stands: the hold and the text of the loaded table.
pub(super) type Loaded = (Hold, String);

/// The record of the table that stands; none while the wall is open.
#[cfg(target_os = "linux")]
pub(super) static STANDING: Mutex<Option<Loaded>> = Mutex::new(None);

/// How often the wall looks at the system.
#[cfg(target_os = "linux")]
const REFRESH: Duration = Duration::from_secs(2);
/// The least time between two warnings with the same text.
#[cfg(target_os = "linux")]
const REPEAT: Duration = Duration::from_secs(60);

#[cfg(target_os = "linux")]
static TICKER: std::sync::Once = std::sync::Once::new();
#[cfg(target_os = "linux")]
static WARNED: Mutex<Option<(String, Instant)>> = Mutex::new(None);

fn locked(standing: &Mutex<Option<Loaded>>) -> MutexGuard<'_, Option<Loaded>> {
    standing.lock().unwrap_or_else(|e| e.into_inner())
}

/// Loads the table for `hold` with `load` and records it. The record stays as it was when the load fails.
pub(super) fn close_noted(
    standing: &Mutex<Option<Loaded>>,
    hold: &Hold,
    dns: Option<&[IpAddr]>,
    load: impl FnOnce(&Hold, Option<&[IpAddr]>) -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    let mut record = locked(standing);
    load(hold, dns)?;
    *record = Some((hold.clone(), table_text(hold, dns)));
    Ok(())
}

/// Takes the table away with `unload` and forgets the record.
pub(super) fn open_noted(
    standing: &Mutex<Option<Loaded>>,
    unload: impl FnOnce() -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    let mut record = locked(standing);
    unload()?;
    *record = None;
    Ok(())
}

/// One look: with the wall open nothing happens. Otherwise the servers are read (`servers`, without the lock)
/// and the table is loaded anew (`load`) only if its text changed. Gives whether it loaded.
pub(super) fn refresh_with(
    standing: &Mutex<Option<Loaded>>,
    servers: impl FnOnce() -> Option<Vec<IpAddr>>,
    load: impl FnOnce(&Hold, Option<&[IpAddr]>) -> anyhow::Result<()>,
) -> anyhow::Result<bool> {
    let Some(seen) = locked(standing).clone() else {
        return Ok(false);
    };
    // No server shown (a file of the tunnel only, a network that is gone, a failed read): the table stays.
    let Some(dns) = servers() else {
        return Ok(false);
    };
    let text = table_text(&seen.0, Some(&dns));
    let mut record = locked(standing);
    // A `close` or `open` in the meantime makes this look stale: the next one starts afresh.
    if text == seen.1 || record.as_ref() != Some(&seen) {
        return Ok(false);
    }
    load(&seen.0, Some(&dns))?;
    *record = Some((seen.0, text));
    Ok(true)
}

/// Starts the one thread of the process that looks for good; later calls do nothing.
#[cfg(target_os = "linux")]
pub(super) fn start_ticker() {
    TICKER.call_once(|| {
        std::thread::spawn(|| loop {
            std::thread::sleep(REFRESH);
            look();
        });
    });
}

#[cfg(target_os = "linux")]
fn look() {
    let load = |hold: &Hold, dns: Option<&[IpAddr]>| super::close_with(super::sys::nft, hold, dns);
    let result = refresh_with(&STANDING, super::resolvers::read_servers, load);
    let mut warned = WARNED.lock().unwrap_or_else(|e| e.into_inner());
    match result {
        Ok(_) => *warned = None,
        Err(e) => warn_paced(&mut warned, format!("cannot refresh the protection: {e:#}")),
    }
}

/// Warns of `text` at once when it is new, then at most once a minute.
#[cfg(target_os = "linux")]
fn warn_paced(warned: &mut Option<(String, Instant)>, text: String) {
    let quiet = warned
        .as_ref()
        .is_some_and(|(old, at)| *old == text && at.elapsed() < REPEAT);
    if !quiet {
        tracing::warn!("{text}");
        *warned = Some((text, Instant::now()));
    }
}

#[cfg(test)]
#[path = "wall_watch_tests.rs"]
mod tests;
