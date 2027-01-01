//! The tray icon: the command channel and dispatcher, and the `TrayBackend` seam the platform crates implement.
//!
//! Files: `core.rs` — `TrayCmd`/`NodeCmd`/`CmdTx`/`Core`, `channel()`/`run()`, the dispatcher
//! `dispatch_tray_cmd()` (the single node item `MENU_NODE` goes to the poller as `NodeCmd::Start`/
//! `Stop`); `menu_build.rs` — pure
//! UI construction without `Core` state: icons by color, menu items (including `struct TrayUi` —
//! the raised icon and its parts), the click handler; `exit_menu.rs` — the submenu
//! "Exit via…" on top of muda: `ExitUi::build`/`apply_exit_menu` from the
//! `app::exit_menu::ExitMenu`;
//! `actions_ui.rs` — the action items under the submenu ("Invite a member" and the checkbox `SERVE_TEXT`);
//! `node_cmd.rs` — `NodeCmd`, the commands to the node poller (re-exported by `core.rs`); `nets_click.rs` — item id →
//! target → page link or node commands, pure; `nets_ui.rs` — the submenus of several networks and the live rows on top of muda;
//! `clipboard.rs` — writing a string to the OS clipboard with an external program (`copy_via`);
//! `backend.rs` — the `TrayBackend` trait: the platform loop, wake-up, opening a link, the clipboard and system notifications;
//! `notify.rs` — the notification seam: `run_notifier` (an external tool without a console window) and `spawn_notify` (a short-lived thread);
//! `browser_link.rs` — the browser and window addresses with a one-time token instead of the permanent one;
//! `window_child.rs` — the desktop window as a child process; `window_program.rs` — the real process and its
//! channels (a child module of `window_child`); `window_sign_in.rs` — the window asks for a new sign-in; `single.rs` — one tray per configuration folder;
//! `test_tray.rs` — a backend stub for tests;
//! `spin.rs` — the spinner of a starting node (frame number, the ticker thread `tray-spin`);
//! `frame_cache.rs` — built spinner frames kept by picture;
//! `icon_retry.rs` — retrying the icon raise with growing pauses (`raise_with_retry`, `IconHost`); `core_wait.rs` — `Core::recv_for`, the pause that handles commands;
//! `core_menu.rs` — `Core::handle_menu`, a click on a menu item (a child module of `core`);
//! `core_cmd.rs` — `TrayCmd` and `CmdTx`; `core_menu_ids.rs` — the `MENU_*` item ids; `core_apply.rs` — `Core::apply_update`, `Core::apply_exits` (child modules of `core`);
//! the tray loop of each OS lives in its platform crate and reaches this module through `Core`.
//! Links: called from `app::tray_role`; `core` knows nothing about the node, the page or `meshtown`
//! — only `TrayCmd`, `QuitSignal`, `LinkFn`, `NodeCmdTx`; it looks at `app::view`/`app::quit`.
//!
//! - `admit_item` — the "a node is waiting to join" menu item
//! - `extras_ui` — the menu items that come and go with the node state
//! - `overload_item` — the "turning members away" menu item
//! - `relaying_item` — the "relaying for other members" menu line
//! - `tunnel_hold` — holds a "Virtual network" click until the node confirms
//! - `tunnel_item` — the "Virtual network" menu checkbox

mod actions_ui;
mod admit_item;
pub(crate) mod app;
mod backend;
mod browser_link;
mod clipboard;
mod core;
mod exit_menu;
mod extras_ui;
mod frame_cache;
mod icon_retry;
mod menu_build;
mod nets_click;
mod nets_ui;
mod node_cmd;
mod notify;
mod overload_item;
pub(crate) mod relaying_item;
mod single;
mod spin;
#[cfg(test)]
pub(crate) mod test_tray;
mod tunnel_hold;
mod tunnel_item;
mod window_child;
mod window_sign_in;

pub use crate::node::output::APP_NAME;
pub use app::quit::{exit_now, QuitSignal};
#[cfg(target_os = "macos")]
pub use app::tray_texts::{
    hidden_icon_hint_text, hidden_icon_title_text, HIDDEN_ICON_LATER_TEXT,
    HIDDEN_ICON_OPEN_SETTINGS_TEXT,
};
pub use backend::TrayBackend;
pub use clipboard::{copy_via, ClipboardTool};
pub(crate) use core::MENU_OPEN;
pub(crate) use core::{channel, run, NodeCmd, TrayCmd};
pub use core::{log_tray, Core};
pub use icon_retry::{raise_with_retry, IconHost, Raise, RetryPlan};
pub use notify::{run_notifier, REASON_NOTIFY_FAILED, REASON_NOTIFY_NO_TOOL};
pub(crate) use single::{enter as enter_single, spawn_show_watcher, Entry};
