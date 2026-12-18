//! The Linux tray: the loop that raises the icon through `tray-icon`.
//!
//! - `event_loop` — the tray loop: raises the icon, retries while no watcher runs, handles commands.

pub(crate) mod event_loop;
