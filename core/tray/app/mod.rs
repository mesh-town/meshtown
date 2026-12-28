//! The application entry point and its bricks.
//!
//! What it does: `snapshot` (a narrow selection of the node's JSON snapshot, parsed once at the boundary), `view`
//! (the color and texts of the icon/menu from that selection), `view_picture` (the icon image: color, ring and disk —
//! the key and input of the raster), `view_disk` (the speed disk in the center of the icon), `view_ring` (the ring of sectors
//! by members for the icon), `view_ring_paint` (the raster of that ring), `exit_menu` (the list of the
//! "Exit via…" submenu from the same snapshot), `mode` (whether the tray is needed at all on this
//! platform) and `quit` (the "Quit" signal with a 15 s watchdog and a hard process exit) — pure
//! bricks with no node and no OS loop; `local_api` — its own HTTP client
//! to the node page: the request, response parsing and classification into `Reply`/`ApiError`;
//! `overview` (the summary of the node's networks), `nets_menu`/`nets_rows`/`nets_texts` (the submenu per network
//! as plain data, its rows and words), `proxy_state` (the proxy menu item: the address or the reason it is "off" — the settings or a run flag), `start_note` (the reason the node didn't start and its menu lines), `tray_texts` and `tray_texts_notice` (the dictionary: all the user-facing strings of the tray screen — menu, hints, the macOS dialog; log and error lines stay with the code), `tray_actions` (the texts of the "Invite a member" tray items),
//! `tray_role` — the `tray` subcommand: finds or starts the node over HTTP (through `local_api`) and
//! drives the icon.
//! What it doesn't do: it doesn't parse command line flags — that is `crate::cli`, which calls
//! `tray_role::run_tray` from the `CliCommand::Tray` branch; the node itself (the `CliCommand::Run` branch) this module
//! doesn't touch at all (the node page is the code of `cli`, `web_gui` and `node`, not the `page` stub).
//! Links: `view`, `view_picture`, `view_disk`, `view_ring`, `view_ring_paint` and `quit` are `pub(crate)`, `tray` reads them (a neighbor
//! at the binary root, not a descendant of `app`); `mode` is private, only `tray_role` calls it;
//! `mode`, `quit`, `view`, `view_picture`, `view_ring`, `view_ring_paint`, `tray_role` are under the build feature
//! `gui` (on by default).
//!
//! - `exit_countries` — the "Exit via…" rows by country
//! - `exit_items` — the exits of a snapshot as menu items
//! - `exit_marks` — marks of an overloaded exit in the "Exit via…" list
//! - `exit_menu_click` — the check marks of the "Exit via…" menu after a click
//! - `members_note` — the tray texts for an excluded computer and a join request
//! - `menu_order` — the order of the menu items that come and go
//! - `view_alert` — the "request waiting" mark in the center of the icon
//! - `view_badge` — the "overloaded exit" dot in the center of the icon
//! - `view_mark` — the shared painter of the two-color marks
//! - `view_ring_types` — the ring value types: roles, colors and counts

#[cfg(feature = "gui")]
pub(crate) mod exit_countries;
#[cfg(feature = "gui")]
pub(crate) mod exit_items;
#[cfg(feature = "gui")]
pub(crate) mod exit_marks;
#[cfg(feature = "gui")]
pub(crate) mod exit_menu;
#[cfg(feature = "gui")]
pub(crate) mod exit_menu_click;
#[cfg(feature = "gui")]
pub(crate) mod local_api;
#[cfg(feature = "gui")]
pub(crate) mod members_note;
#[cfg(feature = "gui")]
pub(crate) mod menu_order;
#[cfg(feature = "gui")]
mod mode;
#[cfg(feature = "gui")]
pub(crate) mod nets_menu;
#[cfg(feature = "gui")]
pub(crate) mod nets_rows;
#[cfg(feature = "gui")]
pub(crate) mod nets_texts;
#[cfg(feature = "gui")]
pub(crate) mod overview;
#[cfg(feature = "gui")]
pub(crate) mod proxy_state;
#[cfg(feature = "gui")]
pub(crate) mod quit;
#[cfg(feature = "gui")]
pub(crate) mod snapshot;
#[cfg(feature = "gui")]
pub(crate) mod start_note;
#[cfg(feature = "gui")]
pub(crate) mod tray_actions;
#[cfg(feature = "gui")]
pub(crate) mod tray_role;
#[cfg(feature = "gui")]
pub(crate) mod tray_texts;
#[cfg(feature = "gui")]
pub(crate) mod view;
#[cfg(feature = "gui")]
pub(crate) mod view_alert;
pub(crate) mod view_badge;
#[cfg(feature = "gui")]
pub(crate) mod view_disk;
mod view_mark;
#[cfg(feature = "gui")]
pub(crate) mod view_picture;
#[cfg(feature = "gui")]
pub(crate) mod view_ring;
#[cfg(feature = "gui")]
pub(crate) mod view_ring_paint;
#[cfg(feature = "gui")]
pub(crate) mod view_ring_types;
