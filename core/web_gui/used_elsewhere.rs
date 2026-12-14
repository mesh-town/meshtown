//! The site names other networks of this node already use. A name is enabled in one network only, so a
//! network may not take a name that another network holds.

use super::host_control::{net_name, SlotHandle};
use crate::config::config_file::NetSlotId;

/// A site name already enabled in one network of this node, and the name of that network.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsedElsewhere {
    pub name: String,
    pub net: String,
}

/// The names used by every slot except `except`, each with its network's name. A slot without a key counts too:
/// its names stay in the file until a key is entered. A new key clears them.
pub(crate) fn used_elsewhere_of(slots: Vec<SlotHandle>, except: &NetSlotId) -> Vec<UsedElsewhere> {
    let mut out = Vec::new();
    for slot in slots.iter().filter(|s| s.id != *except) {
        let cfg = slot.config.lock().unwrap_or_else(|e| e.into_inner());
        let net = net_name(&cfg.network_block(), &slot.id);
        let used = cfg.file_settings.net.ports_used_sites.iter();
        out.extend(used.map(|u| UsedElsewhere {
            name: u.name.clone(),
            net: net.clone(),
        }));
    }
    out
}

#[cfg(test)]
#[path = "used_elsewhere_tests.rs"]
mod tests;
