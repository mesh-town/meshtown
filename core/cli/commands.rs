//! Execution of the console subcommands: `run` in `run/`, the other commands in their own folders
//! (`access`, `town`, `config`, ...) and files. Flag parsing is in `args`.
//!
//! - `access` — the `access` group: who can reach the node page and the proxy
//! - `browser` — starts the system browser on a URL
//! - `client` — the client side of a running node: where it is and one request to it
//! - `config` — the `config` group: the settings file and the settings of a running node
//! - `invite` — prints a single-use invite to the network
//! - `join` — joins a network on the running node or in the settings file
//! - `join_answer` — how `join` reads a refusal or a broken link (a child module of `join`)
//! - `join_offline` — `join` when no node answers: writes the key into the settings file
//! - `leave` — leaves a network and removes its data
//! - `member` — the `member` group: the members of a network and what an admin does
//! - `open` — asks the node for a sign-in link and opens it
//! - `password` — resets the password of the node page
//! - `run` — the `run` subcommand: the flags, the settings file and the start of the node
//! - `status` — the networks of the running node and their state
//! - `stop` — stops the running node and waits until it is gone
//! - `town` — the `town` group: the towns of this computer and their keys
//! - `vpn` — the `vpn` group: the VPN settings from the console

pub(crate) mod access;
mod browser;
mod client;
pub(crate) mod config;
pub(crate) mod invite;
pub(crate) mod join;
mod join_offline;
pub(crate) mod leave;
pub(crate) mod member;
pub(crate) mod open;
pub(crate) mod password;
mod run;
pub(crate) mod status;
pub(crate) mod stop;
pub(crate) mod town;
pub(crate) mod vpn;
pub(crate) use invite::InviteArgs;
pub(crate) use join::JoinArgs;
pub(crate) use leave::LeaveArgs;
pub(crate) use run::{run_node_command, RunArgs};
pub(crate) use status::StatusArgs;
pub(crate) use stop::StopArgs;

pub(crate) use crate::clock::unix_secs as now_unix;
