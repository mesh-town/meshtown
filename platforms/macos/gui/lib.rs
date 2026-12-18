//! The macos desktop tray: implements `TrayBackend` for the core and exports the backend handle `TRAY`.
//!
//! - `autostart` — start at login: a LaunchAgent property list
//! - `backend` — the `TrayBackend` of this OS
//! - `clipboard` — the clipboard tools of this OS
//! - `notify` — system notifications: `notify_un` or `osascript`
//! - `notify_un` — notifications through `UNUserNotificationCenter`
//! - `open_url` — opens a link through the OS
//! - `tray` — the tray loop and the hidden-icon check

#![cfg(target_os = "macos")]

mod autostart;
mod backend;
mod clipboard;
mod notify;
mod notify_un;
mod open_url;
mod tray;

pub use autostart::{MacosAutostart, AUTOSTART};
pub use backend::{MacosTray, TRAY};
