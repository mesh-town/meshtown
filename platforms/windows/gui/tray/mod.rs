//! The Windows tray: the loop that serves the icon.
//!
//! - `event_loop` — the tray loop on the thread message queue, with a 1 s safety timer.

pub(crate) mod event_loop;
