//! The bridge between the node and the web listener: `NodeCtl` implements `web_gui::NodeControl`, a background task
//! accumulates the node snapshot, `run_node_with_ctl` (in `lifecycle.rs`) runs the cycle "start → work → stop or
//! restart into a new network" in one process.
//! What it doesn't do: it doesn't build the real `NodeSnapshot.transport/peers/domains` —
//! `node_ctl::snapshot::collect` fills only part of it (`members`, `socks`, `exit`); it doesn't
//! start the web server itself — that is another module, it is just handed an `Arc<NodeCtl>`.
//! Links: `node::run_node_with_ctl`/`node::run` hold an `Arc<NodeCtl>` and `Relaunch`, call
//! `attach`/`detach`/`next_command`/`stop_on_os_signal`/`replace_effective_settings`; `web_gui::NodeControl` —
//! the only entry from outside the module.
//! Files: `boot_stamp.rs` — the cycle stamp (`boot_id`, `uptime_sec`); `guard_link.rs` — the link to the process memory guard; `proxy_link.rs` — the link to the process proxy; `closed_feed.rs` — the slot's "network closed" channel; `state.rs` — the phase, commands and `NodeCtl`; `state_cycle.rs` — `attach`, `detach`, `next_command`; `state_marks.rs` — phase marks; `gates.rs` — the phase gates for page requests;
//! `control.rs` — the page actions (`impl web_gui::NodeControl`); `control_invites.rs` — the open-invite list and note edit; `invite_wait.rs` — waiting for
//! a sign-in by invite; `task.rs` — the background snapshot collection;
//! `live_paths.rs` — which settings paths take effect without a restart; `relaunch.rs` — rebuilding
//! `NodeConfig` when the network changes; `restart.rs` — restart and the fall back to waiting after a failed start; `settings_swap.rs` — replacing the effective settings as a whole; `peer_addr.rs` — member address strings and their parsing;
//! `snapshot.rs` — collecting `NodeSnapshot` from a running node.
//!
//! - `control_domains` — the page actions on domains
//! - `control_invites_text` — the strings of the invites that this node made
//! - `control_member_log` — the page action that reads the log of a member
//! - `control_members` — the page actions on the membership list
//! - `control_node` — the page actions on the node: snapshot, address, settings
//! - `invite_follow` — restarts a redeem attempt when the tunnel interface changes
//! - `last_id` — the id of the last attached node, kept in the slot
//! - `leave_net` — the questions the node cycle asks between two starts
//! - `members_seen` — the ages of the signs of life of known nodes
//! - `tunnel_ctl` — the control of the tunnel helper
//! - `used_sites_link` — the link from the settings to the used site names

mod boot_stamp;
mod closed_feed;
mod control;
mod control_domains;
mod control_invites;
mod control_invites_text;
mod control_member_log;
mod control_members;
mod control_node;
mod gates;
mod guard_link;
mod invite_follow;
mod invite_wait;
mod last_id;
mod leave_net;
mod live_paths;
mod members_seen;
mod peer_addr;
mod proxy_link;
mod relaunch;
mod restart;
mod settings_swap;
mod state;
mod task;
#[cfg(feature = "tunnel")]
mod tunnel_ctl;
mod used_sites_link;
#[cfg(all(feature = "tunnel", test))]
pub(crate) use tunnel_ctl::stub::stub as tunnel_stub;
#[cfg(feature = "tunnel")]
pub(crate) use tunnel_ctl::{
    start as start_tunnel_control, tunnel_handle, Restart, Restarter, SavedWish, SlotProbe,
    TunnelStatus,
};

pub(crate) mod snapshot;

pub(crate) use live_paths::apply_log_capacity;
pub use peer_addr::peer_lines;
pub use relaunch::Relaunch;
pub(crate) use state::Cmd;
pub use state::NodeCtl;
