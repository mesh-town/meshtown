//! The TUN mode: the helper `tunnel-helper` and the service `tunnel-service` (see "Two processes" below).
//!
//! The helper is a hidden subcommand, started with administrator rights. It brings up a TUN device through tun2proxy that forwards to the node's local SOCKS port, installs the routes
//! and the DNS, reports its state on a local control channel and removes everything on `stop`, when the parent
//! process dies or on an error. `--restore` puts the DNS back from the state file after a crash.
//!
//! Two processes use this folder:
//! - `tunnel-helper` — one helper per tunnel, started with administrator rights by the node.
//!   Entry: `cli/entry.rs` calls `run_helper` in `run.rs`.
//! - `tunnel-service` — one service per machine, with system rights, asked through a pipe or socket.
//!   Entry: `cli/entry.rs` calls `run_command` in `service/command.rs`.
//!
//! Other modules:
//! - `apps/` — which applications go into the mesh, and the routing decision
//! - `args` — arguments of `tunnel-helper`; the control token comes from a file
//! - `client` — the node's side of the control channel: signed requests and answers
//! - `control` — the control channel on 127.0.0.1, signed with the token
//! - `dns` — puts the DNS back after the tunnel or a crash
//! - `elevate/` — starts the helper with administrator rights
//! - `guard` — checks before the tunnel comes up: other VPN, physical interface
//! - `launch` — prepares token file, control port and arguments before the helper starts
//! - `parent` — parent watch: the helper stops when the node is gone
//! - `proc_start` — start time of a process by id; detects a reused pid
//! - `run` — the helper's life: check, record, bring up, keep, take down
//! - `service/` — the tunnel service: one tunnel for the machine, held with system rights
//! - `state` — state file: what the helper changed, for the node and `--restore`
//! - `win_route` — windows default route: adapter, metric and its correction

pub(crate) mod apps;
mod args;
pub(crate) mod client;
mod control;
mod dns;
pub(crate) mod elevate;
pub(crate) mod guard;
pub(crate) mod launch;
pub(crate) mod parent;
pub(crate) mod proc_start;
mod run;
pub(crate) mod service;
pub(crate) mod state;
pub(crate) mod win_route;

pub(crate) use args::HelperArgs;
pub(crate) use run::run_helper;

#[cfg(test)]
#[path = "args_tests.rs"]
mod args_tests;
#[cfg(test)]
#[path = "client_tests.rs"]
mod client_tests;
#[cfg(test)]
#[path = "control_tests.rs"]
mod control_tests;
#[cfg(test)]
#[path = "dns_tests.rs"]
mod dns_tests;
#[cfg(test)]
#[path = "guard_tests.rs"]
mod guard_tests;
#[cfg(test)]
#[path = "launch_tests.rs"]
mod launch_tests;
#[cfg(test)]
#[path = "parent_tests.rs"]
mod parent_tests;
#[cfg(test)]
#[path = "state_tests.rs"]
mod state_tests;
#[cfg(test)]
#[path = "win_route_tests.rs"]
mod win_route_tests;
