//! The tunnel control's view of the slot map: a restart of every live slot.

use std::sync::Arc;

use super::slots::HostSlots;
use crate::node::node_ctl::{Restart, Restarter, SlotProbe};

impl Restart for Arc<HostSlots> {
    /// One restart per slot present now; each slot's transport sockets are created once, so each must follow.
    fn restarters(&self) -> Vec<Restarter> {
        let slots = self.read();
        let restarts = slots.iter().map(|slot| slot.ctl.clone());
        restarts
            .map(|ctl| -> Restarter { Box::new(move || ctl.request_restart()) })
            .collect()
    }

    /// The same slots with a look at each one's phase.
    fn slots(&self) -> Vec<SlotProbe> {
        let slots = self.read();
        let probe = |ctl: std::sync::Arc<crate::node::node_ctl::NodeCtl>| {
            let (restart, look) = (ctl.clone(), ctl);
            SlotProbe {
                restart: Box::new(move || restart.request_restart()),
                state: Box::new(move || look.slot_state()),
            }
        };
        slots.iter().map(|slot| probe(slot.ctl.clone())).collect()
    }
}

#[cfg(test)]
#[path = "tunnel_restart_tests.rs"]
mod tests;
