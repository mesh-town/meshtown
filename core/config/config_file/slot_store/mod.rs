//! Per-network slot storage: the identifier of a slot, the slot folders under `nets/` beside the main
//! settings file, setting a slot aside, the file access seam (`SettingsFile`) and building the start
//! settings of an added slot.
//!
//! - `aside` — sets a slot folder aside as `left-<id>-<stamp>`
//! - `fresh` — builds the start settings of a slot that has no file yet
//! - `ids` — a new slot id that no folder uses
//! - `invited` — the peers named by the invite a slot was added with
//! - `kept_invites` — the invites this node made, kept for the page
//! - `layout` — where the slot folders live
//! - `list` — reads the slot folders of `nets/`
//! - `prepare` — builds the start settings of a slot from the main run settings
//! - `prepare_log` — what the log says about a slot file at the start
//! - `settings_file` — the file seam: where a slot reads and writes its settings
//! - `slot_id` — `NetSlotId` — `main` or six base32 characters
//! - `used` — the used site names that a saved slot folder lists

mod aside;
mod fresh;
mod ids;
mod invited;
mod kept_invites;
mod layout;
mod list;
mod prepare;
mod prepare_log;
mod settings_file;
mod slot_id;
mod used;

pub use aside::{set_aside_main, set_aside_slot};
pub use fresh::{copy_shared_net, new_net_slot};
pub use ids::new_slot_id;
pub use invited::{forget_invited_peers, load_invited_peers, save_invited_peers};
pub use kept_invites::{keep, kept, kept_hashes, kept_invites_path_beside, prune, KeptInvite};
pub use layout::net_slot_path;
pub use list::{list_net_slots, NetSlotOnDisk};
pub use prepare::prepare_net_slot;
pub use settings_file::{LoadedSettings, MainFile, NetFile, SettingsFile};
pub use slot_id::NetSlotId;
pub use used::used_sites_of_slot;

#[cfg(test)]
#[path = "list_tests.rs"]
mod list_tests;

#[cfg(test)]
#[path = "prepare_tests.rs"]
mod prepare_tests;
