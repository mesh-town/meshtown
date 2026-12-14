//! The used site names a saved slot folder lists, read apart from starting the slot.

use crate::config::config_file::LoadedNetFile;
use crate::ports_sharing::sites::UsedSite;

/// The names the folder lists in `ports.used_sites`; `None` when the file cannot be read, so it says nothing.
/// A folder without a key, or with a key that does not parse, still lists its names: its network does not
/// start, and the names stay until the network leaves.
pub fn used_sites_of_slot(file: &LoadedNetFile) -> Option<Vec<UsedSite>> {
    match file {
        LoadedNetFile::Parsed(p) => Some(p.net.ports_used_sites.clone()),
        LoadedNetFile::Absent | LoadedNetFile::Unreadable(_) | LoadedNetFile::Invalid(_) => None,
    }
}

#[cfg(test)]
#[path = "used_tests.rs"]
mod tests;
