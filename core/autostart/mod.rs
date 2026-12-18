//! Start at login: the entry that launches the tray app when the user signs in.
//!
//! The platform crate provides an [`AutostartBackend`] and registers it with [`install`];
//! the node page reads and changes the entry through it. The texts of the entries for all
//! systems are pure functions here, so they are checked on any host.
//!
//! - `backend` — the backend trait, the state of the login entry and the rule for changing it
//! - `desktop_file` — the text of the Linux autostart `.desktop` entry
//! - `file_entry` — an entry that is one file, shared by macOS and Linux
//! - `launch_agent` — the text of the macOS LaunchAgent property list
//! - `run_key` — the Windows `Run` registry value

mod backend;
mod desktop_file;
mod file_entry;
mod launch_agent;
mod run_key;

#[cfg(test)]
pub(crate) mod fake;

pub use backend::{
    install, installed, plan_change, refresh_on_start, AutostartBackend, Change, EntryState,
};
pub use desktop_file::{desktop_entry, desktop_entry_path, desktop_switched_off};
pub use file_entry::FileEntry;
pub use launch_agent::{
    launch_agent_path, launch_agent_plist, launch_agent_switched_off, mac_launch, MacLaunch,
};
pub use run_key::{run_entry_state, run_value, APPROVED_KEY, RUN_KEY, VALUE_NAME};
