//! The macOS tray: the loop of `NSApplication` and the check of a hidden icon.
//!
//! - `event_loop` — the tray loop on `NSApplication`, without a Dock icon.
//! - `hidden_icon` — checks whether the menu bar hides the icon; shows an "Open settings" window.

pub(crate) mod event_loop;
pub(crate) mod hidden_icon;
