//! The TUN helper: the hidden `tunnel-helper` subcommand, started with administrator rights.
//!
//! It brings up a TUN device through tun2proxy that forwards to the node's local SOCKS port, installs the routes
//! and the DNS, reports its state on a local control channel and removes everything on `stop`, when the parent
//! process dies or on an error. `--restore` puts the DNS back from the state file after a crash.

mod args;
mod control;
mod dns;
// Used by the node once it starts the helper.
#[allow(dead_code)]
mod elevate;
mod guard;
mod parent;
mod run;
mod state;

pub(crate) use args::HelperArgs;
pub(crate) use run::run_helper;

#[cfg(test)]
#[path = "args_tests.rs"]
mod args_tests;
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
#[path = "parent_tests.rs"]
mod parent_tests;
#[cfg(test)]
#[path = "state_tests.rs"]
mod state_tests;
