//! The node page: `router` registers routes by group (the static ones from the `pages` table, the
//! network routes under two prefixes and the process routes once), then the shared `fallback` (404) and a
//! layer of headers and guards. Handlers are in neighboring files by group (`pages`, `state`, `config`,
//! `peers`, `domains`, `actions`, `network`, `nets`, `overview`, `auth`, `auth_password`, `token_rotate`), shared helpers are in
//! `helpers.rs`, the slot a request addresses is read by `slot_param`.
//!
//! - `apps` — `GET /api/apps/installed`: the applications on this computer
//! - `browser_probe` — `GET /api/browser-probe`: whether the proxy saw the probe
//! - `exit_internal_check` — `POST /api/exit-internal/check`: private-address sites
//! - `idle` — `POST /api/idle`: the idle mode of the process
//! - `inspect` — `POST /api/network/inspect`: what a key or invite is
//! - `invites` — the open invites of a network and the label edit
//! - `join_target` — chooses the slot for `POST /api/network/join`
//! - `latest_release` — `GET /api/latest-release`: the latest release tag
//! - `log` — `/api/log` and its download
//! - `network_invite` — the sign-in by an invite string
//! - `page_encoding` — the content coding of the static pages
//! - `pending_invites` — which slot already waits for the invite to a network
//! - `process_overlay` — the process block of an added slot
//! - `router` — the routes by group
//! - `shadowsocks` — the phone keys of the Shadowsocks server
//! - `state_fresh` — `/api/state`, `/api/overview` and `/api/nets` wait for fresh snapshots after an idle page
//! - `state_host` — the keys of `/api/state` that name the slot and networks
//! - `state_net` — the network keys of `/api/state`
//! - `support_log` — the log files of the node in the support report
//! - `support_redact` — masks secrets in the text of the support report
//! - `support_report` — `/api/support-report`: one text file for support
//! - `table` — the route table and its paths, the shared `fallback` (404), headers and guards
//! - `tunnel` — the tunnel block of `/api/state` and `POST /api/tunnel/repair`
//! - `worker_reset` — the answer to a browser that asks for a service worker script

mod actions;
mod apps;
mod auth;
mod auth_password;
mod browser_probe;
mod config;
mod domains;
mod exit_internal_check;
pub(crate) mod helpers;
mod idle;
mod inspect;
#[cfg(test)]
pub(crate) mod invite_fixture;
mod invites;
mod join_target;
mod latest_release;
mod log;
pub(crate) mod nets;
mod network;
mod network_invite;
mod overview;
mod page_encoding;
mod pages;
#[cfg(feature = "ui-from-disk")]
pub use pages::set_ui_dir;
mod peers;
mod pending_invites;
mod process_overlay;
mod router;
mod shadowsocks;
pub(crate) mod slot_param;
mod state;
mod state_fresh;
mod state_host;
mod state_net;
mod support_log;
mod support_redact;
mod support_report;
mod table;
mod token_rotate;
mod tunnel;
mod worker_reset;

pub(crate) use router::router;
pub(crate) use support_log::parts_body;
pub(crate) use support_report::report_parts;
pub(crate) use table::RouteTable;

#[cfg(test)]
#[path = "apps_tests.rs"]
mod apps_tests;

#[cfg(test)]
#[path = "browser_probe_tests.rs"]
mod browser_probe_tests;

#[cfg(test)]
#[path = "exit_internal_check_tests.rs"]
mod exit_internal_check_tests;

#[cfg(test)]
#[path = "latest_release_tests.rs"]
mod latest_release_tests;

#[cfg(test)]
#[path = "state_tunnel_tests.rs"]
mod state_tunnel_tests;

#[cfg(test)]
#[path = "net_routes_tests.rs"]
mod net_routes_tests;
