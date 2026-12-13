//! The node's control of the tunnel helper: turning the tunnel on, keeping it, turning it off and repairing what a
//! crashed helper left behind. It works through three small traits (the helper's channel, the rebinding of the
//! node's own sockets, the route lookup) so that everything is tested with stand-ins; the node wires the real ones
//! in.

mod actor;
mod ctl;
mod enable;
mod halt;
mod hold_push;
mod lift;
mod links;
mod lost_start;
mod notes;
mod orphan;
mod proxy_live;
mod start;
mod start_timing;
mod status;
mod upkeep;
mod wishes;

#[cfg(test)]
mod fakes;
#[cfg(test)]
pub(crate) mod stub;

pub(crate) use actor::tunnel_handle;
#[cfg(test)]
pub(crate) use actor::{install, Cmd, TunnelHandle};
pub(crate) use ctl::TunnelCtl;
pub(crate) use links::{Restart, Restarter, SlotProbe, SlotState};
pub(crate) use start::start;
pub(crate) use status::TunnelStatus;

#[cfg(test)]
#[path = "failed_start_tests.rs"]
mod failed_start_tests;
#[cfg(test)]
#[path = "follow_tests.rs"]
mod follow_tests;
#[cfg(test)]
#[path = "late_start_tests.rs"]
mod late_start_tests;
#[cfg(test)]
#[path = "lost_start_tests.rs"]
mod lost_start_tests;
#[cfg(test)]
#[path = "no_restore_tests.rs"]
mod no_restore_tests;
#[cfg(test)]
#[path = "node_rebind_tests.rs"]
mod node_rebind_tests;
#[cfg(test)]
#[path = "orphan_cancel_tests.rs"]
mod orphan_cancel_tests;
#[cfg(test)]
#[path = "orphan_late_tests.rs"]
mod orphan_late_tests;
#[cfg(test)]
#[path = "orphan_tests.rs"]
mod orphan_tests;
#[cfg(test)]
#[path = "orphan_unbind_tests.rs"]
mod orphan_unbind_tests;
#[cfg(test)]
#[path = "proxy_live_tests.rs"]
mod proxy_live_tests;
#[cfg(test)]
#[path = "reconnect_tests.rs"]
mod reconnect_tests;
#[cfg(test)]
#[path = "release_absent_tests.rs"]
mod release_absent_tests;
#[cfg(test)]
#[path = "release_tests.rs"]
mod release_tests;
#[cfg(test)]
#[path = "restart_tests.rs"]
mod restart_tests;
#[cfg(test)]
#[path = "retry_tests.rs"]
mod retry_tests;
#[cfg(test)]
#[path = "route_wait_tests.rs"]
mod route_wait_tests;
#[cfg(test)]
#[path = "slot_wait_tests.rs"]
mod slot_wait_tests;
#[cfg(test)]
#[path = "start_timing_tests.rs"]
mod start_timing_tests;
#[cfg(test)]
#[path = "tunnel_actor_tests.rs"]
mod tunnel_actor_tests;
#[cfg(test)]
#[path = "tunnel_ctl_tests.rs"]
mod tunnel_ctl_tests;
#[cfg(test)]
#[path = "wish_tests.rs"]
mod wish_tests;
