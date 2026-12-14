//! The used site names of the saved networks. The folders are read and the lists go into the directory of the
//! proxy before the main network starts, so a name of a saved network never takes another way while the
//! networks come up. A folder that cannot be read lists nothing; a folder of a town that is already
//! listed (a copy) adds nothing, or it would close a name of the other network.

use super::saved_slots::{slot_key, Running};
use super::slots::HostSlots;
use crate::config::config_file::{
    list_net_slots, prepare_net_slot, used_sites_of_slot, NetSlotId, RunConfig,
};
use crate::ports_sharing::sites::UsedSite;

/// One saved folder as read: the names it lists, and what the start settings made of it.
pub(crate) struct ReadSlot {
    pub(super) id: NetSlotId,
    /// `None` when the file cannot be read.
    used: Option<Vec<UsedSite>>,
    pub(super) run: Result<RunConfig, String>,
}

impl ReadSlot {
    /// The names this folder adds; `seen` holds the towns listed so far and learns the town of this folder.
    fn names<'a>(&'a self, seen: &mut Running) -> Option<&'a [UsedSite]> {
        let names = self.used.as_deref()?;
        let town = self.run.as_ref().ok().and_then(town_of);
        match town {
            Some(town) if seen.slot_of(&town).is_some() => None,
            Some(town) => {
                seen.0.push((town, self.id.clone()));
                Some(names)
            }
            None => Some(names),
        }
    }
}

/// The town a prepared folder belongs to; `None` when its key does not parse.
fn town_of(run: &RunConfig) -> Option<String> {
    let parsed = slot_key(run).ok()?;
    Some(parsed.key.subkeys().network_id_hex())
}

/// Reads every saved folder; nothing is started and nothing is logged here. Without a main settings file
/// there are no folders.
fn read_saved_slots(main: &RunConfig, now_unix: u64) -> Vec<ReadSlot> {
    let Some(file) = main.file.as_ref() else {
        return Vec::new();
    };
    let read = |slot: crate::config::config_file::NetSlotOnDisk| ReadSlot {
        id: slot.id.clone(),
        used: used_sites_of_slot(&slot.file),
        run: prepare_net_slot(main, slot, now_unix),
    };
    list_net_slots(file.path()).into_iter().map(read).collect()
}

impl HostSlots {
    /// Reads the saved folders and writes their lists into the directory of the proxy. The caller starts the
    /// networks later with the returned folders. Without a proxy front there is nowhere to write.
    pub(crate) fn read_and_list_saved(
        &self,
        main: Option<&RunConfig>,
        now_unix: u64,
    ) -> Vec<ReadSlot> {
        let Some(main) = main else {
            return Vec::new();
        };
        let read = read_saved_slots(main, now_unix);
        let mut seen = Running::of_main(main);
        for slot in &read {
            if let Some(names) = slot.names(&mut seen) {
                self.write_used_sites(&slot.id, names);
            }
        }
        read
    }

    /// Writes the list of the network `id` into the directory of the proxy.
    fn write_used_sites(&self, id: &NetSlotId, names: &[UsedSite]) {
        let front = self.proxy.get().and_then(|seat| seat.front());
        front
            .iter()
            .for_each(|f| f.nets().set_used_sites(id, names));
    }

    /// The network `id` leaves the process: its names go at once and no controller writes them back.
    pub(super) fn leave_used_sites(&self, id: &NetSlotId) {
        let front = self.proxy.get().and_then(|seat| seat.front());
        front.iter().for_each(|f| f.nets().leave_used_sites(id));
    }
}

#[cfg(test)]
#[path = "saved_lists_tests.rs"]
mod tests;
