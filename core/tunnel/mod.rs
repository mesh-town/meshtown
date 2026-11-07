//! The TUN helper: the hidden `tunnel-helper` subcommand, started with administrator rights.
//!
//! It brings up a TUN device through tun2proxy that forwards to the node's local SOCKS port, installs the routes
//! and the DNS, reports its state on a local control channel and removes everything on `stop`, when the parent
//! process dies or on an error. `--restore` puts the DNS back from the state file after a crash.

mod args;
// The node's side of the channel, the start and the elevation: used by the node once it starts the helper.
#[allow(dead_code)]
pub(crate) mod client;
mod control;
mod dns;
#[allow(dead_code)]
pub(crate) mod elevate;
#[allow(dead_code)]
pub(crate) mod guard;
#[allow(dead_code)]
pub(crate) mod launch;
#[allow(dead_code)]
pub(crate) mod parent;
#[allow(dead_code)]
pub(crate) mod proc_start;
mod run;
#[allow(dead_code)]
pub(crate) mod state;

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
