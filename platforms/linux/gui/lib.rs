//! The linux desktop tray: implements `TrayBackend` for the core and exports the backend handle `TRAY`.
//!
//! - `autostart` — start at login: an XDG `.desktop` file or the Background portal
//! - `autostart_portal` — start at login inside a Flatpak sandbox
//! - `backend` — the `TrayBackend` of this OS
//! - `clipboard` — the clipboard tools of this OS
//! - `notify` — system notifications: the portal or `notify-send`
//! - `open_url` — opens a link through the OS
//! - `tray` — the tray loop (`tray/event_loop.rs`)

#![cfg(target_os = "linux")]

mod autostart;
mod autostart_portal;
mod backend;
mod clipboard;
mod notify;
mod open_url;
mod tray;

pub use autostart::{LinuxAutostart, AUTOSTART};
pub use backend::{LinuxTray, TRAY};
