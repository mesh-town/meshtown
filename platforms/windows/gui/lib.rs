//! The windows desktop tray: implements `TrayBackend` for the core and exports the backend handle `TRAY`.
//!
//! - `autostart` — start at login: a value under the `Run` registry key
//! - `backend` — the `TrayBackend` of this OS
//! - `clipboard` — the clipboard tools of this OS
//! - `notify` — system notifications: a toast raised by `powershell.exe`
//! - `open_url` — opens a link through the OS
//! - `tray` — the tray loop (`tray/event_loop.rs`)

#![cfg(target_os = "windows")]

mod autostart;
mod backend;
mod clipboard;
mod notify;
mod open_url;
mod tray;

pub use autostart::{WindowsAutostart, AUTOSTART};
pub use backend::{WindowsTray, TRAY};
