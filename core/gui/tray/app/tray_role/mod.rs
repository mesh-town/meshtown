//! The `tray` role of the subcommand: runtime and graphics checks, config reading, its own polling loop
//! for the node, and the switch to the tray loop. The poller is that loop: it asks the local node for the summary of its networks
//! (`GET /api/overview`) over HTTP every 10 seconds (`poll_interval`; every second until a started node answers) and sends the result to the menu. Files: `run.rs` — arguments and startup (`TrayArgs`, `run_tray`), the link
//! to the page, reading `web-token`, child processes; `poll_types.rs` — timeouts and `PollEnv` between
//! startup and the poller; `api.rs` — talking to the node over HTTP and the start policy; `views.rs` —
//! ready and under-construction tray views; `poller.rs` — the poller's main loop (event selection);
//! `poller_phase.rs` — the phase and transitions on the node's reply; `poller_view.rs` — drawing a changed view and the exits submenu; `poller_stop.rs` — the "Stop" and
//! "Quit" procedures; `poller_exit.rs` — editing the list of selected exits on a command from the submenu and the "Allow opening sites
//! via this computer" checkbox (`exit.enabled`);
//! `poller_invite.rs` — "Invite a member": the node's invite to the clipboard
//! and the return of the item's label via `PollTiming.note_visible_for`.
//! `overview_poll.rs` — asks the node for the summary of its networks;
//! `poller_cmd.rs` — the poller's reaction to a menu command.
//! `first_run.rs` — opens the node page once per tray process when the node has no network yet (the setup wizard).
//! `start_fail.rs` — the reason the node refused, for the menu (proxy port, node log).
//! Links: `run_tray()` is the only call from outside (`app::mod`, `crate::cli`), it passes the poller
//! `poller::poll_node` and gets the exit code back from it; the poller itself knows nothing of `crate::gui::tray`.
//!
//! - `autostart_refresh` — repoints a login entry that leads to another copy
//! - `config_doc` — the `/api/config` response as the poller reads it
//! - `poll_pace` — the poll timers
//! - `poller_events` — detects important events between two polls for notices
//! - `poller_tunnel` — the "Virtual network" checkbox: a `GET`, then a `PUT`

mod api;
mod autostart_refresh;
mod config_doc;
mod first_run;
mod overview_poll;
mod poll_pace;
mod poll_types;
mod poller;
mod poller_cmd;
mod poller_events;
mod poller_exit;
mod poller_invite;
mod poller_phase;
mod poller_stop;
mod poller_tunnel;
mod poller_view;
mod run;
mod start_fail;
mod views;

pub use run::{run_tray, TrayArgs};
