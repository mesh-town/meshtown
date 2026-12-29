//! The page's view of the slot map: `HostControl` over `HostSlots`.

use super::notices::Notice;
use super::slots::HostSlots;
use crate::config::config_file::NetSlotId;
use crate::node::output::say;
use crate::proxy::ProxyFront;
use crate::transport::net::idle;
use crate::web_gui::{AddedSlot, HostControl, HostError, SlotHandle};

impl HostControl for HostSlots {
    fn slot(&self, id: &NetSlotId) -> Option<SlotHandle> {
        let slots = self.read();
        slots
            .iter()
            .find(|s| s.handle.id == *id)
            .map(|s| s.handle.clone())
    }

    fn main_slot(&self) -> SlotHandle {
        self.slot(&NetSlotId::main())
            .expect("the main slot is created with the map and never removed")
    }

    fn slots(&self) -> Vec<SlotHandle> {
        self.read().iter().map(|s| s.handle.clone()).collect()
    }

    fn stop_all(&self) {
        self.stop_all_from_page();
    }

    fn broken(&self) -> Vec<NetSlotId> {
        self.broken_ids()
    }

    fn add_slot(&self) -> Result<AddedSlot, HostError> {
        self.add_new_slot()
    }

    fn retire_slot(&self, id: &NetSlotId, announced: bool) -> Result<(), HostError> {
        self.retire(id, announced)
    }

    fn claim_proxy(&self, id: &NetSlotId) -> Result<(), HostError> {
        self.claim(id, true)
    }

    fn proxy_net(&self) -> NetSlotId {
        let seat = self.proxy.get();
        seat.map_or_else(NetSlotId::main, |s| s.chosen())
    }

    fn proxy_front(&self) -> Option<ProxyFront> {
        self.proxy.get().and_then(|s| s.front())
    }

    fn browser_probe_seen(&self, id: &str) -> bool {
        self.proxy_front().is_some_and(|f| f.probes().seen(id))
    }

    fn set_idle(&self, on: bool) {
        // `set(true)` needs the tokio runtime of the caller: the page handler runs on it.
        if idle::process().set(on) {
            say("idle", if on { "idle mode on" } else { "idle mode off" });
        }
    }

    fn notices(&self) -> Vec<Notice> {
        self.notices.list()
    }

    fn ack_notice(&self, id: u64) -> bool {
        self.notices.ack(id)
    }
}

#[cfg(test)]
#[path = "control_probe_tests.rs"]
mod probe_tests;

#[cfg(test)]
#[path = "control_idle_tests.rs"]
mod idle_tests;
