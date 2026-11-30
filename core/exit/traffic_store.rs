//! Exit traffic per day, on disk: the 7-day totals survive a node restart.
//!
//! What it does: keeps in `exit-traffic.json` next to the settings file the bytes through the exit
//! per UTC day, peer and direction; `load` reads them at node start, `save` writes them.
//! What it doesn't do: does not know the network id (the file lives in the network's folder);
//! a missing file is an empty result silently; bad JSON, an unknown version, days outside the window and
//! unreadable ids are dropped, with a `say("cache", …)` line for a bad file; no error takes the node down.
//! Links: `ExitTraffic::with_path` loads and `ExitTraffic::flush` saves; writing goes through
//! `config_file::write_tmp_and_rename`.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::traffic::Direction;
use crate::config::config_file::write_tmp_and_rename;
use crate::node::output::say;
use crate::transport::net::PeerId;

/// File name; the file is kept next to the settings file.
pub const TRAFFIC_FILE_NAME: &str = "exit-traffic.json";
pub const TRAFFIC_FORMAT_VERSION: u8 = 1;
/// How many UTC days (today and the previous ones) the totals cover.
pub const WINDOW_DAYS: u64 = 7;
const SECS_PER_DAY: u64 = 86_400;

/// Bytes per UTC day (`unix_secs / 86400`), peer and direction.
pub type Days = BTreeMap<u64, HashMap<(PeerId, Direction), u64>>;

#[derive(Serialize, Deserialize)]
struct TrafficFile {
    version: u8,
    days: Vec<DayEntry>,
}

#[derive(Serialize, Deserialize)]
struct DayEntry {
    day: u64,
    peers: Vec<PeerEntry>,
}

#[derive(Serialize, Deserialize)]
struct PeerEntry {
    id: String,
    through_peer: u64,
    through_us: u64,
}

/// `config` has no parent directory — `None`.
pub fn exit_traffic_path_beside(config: &Path) -> Option<PathBuf> {
    config.parent().map(|dir| dir.join(TRAFFIC_FILE_NAME))
}

/// The UTC day of a Unix time.
pub fn day_of(unix_secs: u64) -> u64 {
    unix_secs / SECS_PER_DAY
}

/// The first day of the window that ends at `today`.
pub fn window_start(today: u64) -> u64 {
    today.saturating_sub(WINDOW_DAYS - 1)
}

/// Drops the days older than the window.
pub fn trim(days: &mut Days, today: u64) {
    days.retain(|&day, _| day >= window_start(today));
}

fn read_text(path: &Path) -> Result<Option<String>, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

fn add_day(days: &mut Days, entry: DayEntry, today: u64) {
    if entry.day < window_start(today) {
        return;
    }
    let bucket = days.entry(entry.day).or_default();
    for p in entry.peers {
        let Ok(id) = p.id.parse::<PeerId>() else {
            continue;
        };
        for (dir, bytes) in [
            (Direction::ThroughPeer, p.through_peer),
            (Direction::ThroughUs, p.through_us),
        ] {
            if bytes == 0 {
                continue;
            }
            let slot = bucket.entry((id, dir)).or_default();
            *slot = slot.saturating_add(bytes);
        }
    }
}

fn parse(text: &str, today: u64) -> Result<Days, String> {
    let file: TrafficFile = serde_json::from_str(text).map_err(|e| e.to_string())?;
    if file.version != TRAFFIC_FORMAT_VERSION {
        return Err(format!(
            "version {}, expected {TRAFFIC_FORMAT_VERSION}",
            file.version
        ));
    }
    let mut days = Days::new();
    for entry in file.days {
        add_day(&mut days, entry, today);
    }
    Ok(days)
}

/// Reads the file; never fails. No file — empty silently; a bad file — empty and a log line.
pub fn load(path: &Path, today: u64) -> Days {
    let read = read_text(path).and_then(|t| t.map_or(Ok(Days::new()), |t| parse(&t, today)));
    read.unwrap_or_else(|e| {
        say("cache", format!("file {} not used: {e}", path.display()));
        Days::new()
    })
}

fn to_file(days: &Days) -> TrafficFile {
    let entry = |(&day, bucket): (&u64, &HashMap<(PeerId, Direction), u64>)| {
        let mut per: BTreeMap<String, (u64, u64)> = BTreeMap::new();
        for (&(id, dir), &bytes) in bucket {
            let v = per.entry(id.to_string()).or_default();
            *super::traffic::slot(dir, &mut v.0, &mut v.1) = bytes;
        }
        let peers = per
            .into_iter()
            .map(|(id, (through_peer, through_us))| PeerEntry {
                id,
                through_peer,
                through_us,
            });
        DayEntry {
            day,
            peers: peers.collect(),
        }
    };
    TrafficFile {
        version: TRAFFIC_FORMAT_VERSION,
        days: days.iter().map(entry).collect(),
    }
}

/// Writes the whole file through a temporary one; the error text names the path.
pub fn save(path: &Path, days: &Days) -> Result<(), String> {
    let text = serde_json::to_string(&to_file(days))
        .map_err(|e| format!("file {} not serialized: {e}", path.display()))?;
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    let tmp = dir.join(format!("{TRAFFIC_FILE_NAME}.tmp-{}", std::process::id()));
    write_tmp_and_rename(&tmp, path, &text)
        .map_err(|e| format!("file {} not written: {e}", path.display()))
}

#[cfg(test)]
#[path = "traffic_store_tests.rs"]
mod tests;
