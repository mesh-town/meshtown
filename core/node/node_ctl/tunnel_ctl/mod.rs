//! The node's control of the tunnel helper: turning the tunnel on, keeping it, turning it off and repairing what a
//! crashed helper left behind. It works through three small traits (the helper's channel, the rebinding of the
//! node's own sockets, the route lookup) so that everything is tested with stand-ins; the node wires the real ones
//! in.
//!
//! - `actor` — the actor loop: one queue for wishes and periodic looks
//! - `ctl` — the controller: the status and its state
//! - `enable` — turns the tunnel on and off
//! - `halt` — stops the helper and waits until it is gone
//! - `hold_push` — tells the tunnel service about a new app list or strictness
//! - `lift` — lifts the protection of the apps once the VPN is off
//! - `links` — what the controller needs from the outside
//! - `lost_start` — a start that the service lost by a restart
//! - `notes` — the words that say why the VPN is down
//! - `orphan` — a start that was taken back while the helper was starting
//! - `proxy_live` — the proxy that changes under a running tunnel
//! - `start` — the start of the tunnel control in the node process
//! - `start_timing` — the time of each start phase, as one journal line
//! - `status` — what the node says about the tunnel
//! - `upkeep` — the periodic look at the helper, the start check and repair
//! - `wishes` — what the process told the tunnel, readable at once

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
pub(crate) use links::{Restart, Restarter, SavedWish, SlotProbe, SlotState};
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
#[path = "refused_wish_tests.rs"]
mod refused_wish_tests;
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
