//! The `run` subcommand: the flags, the settings file and the start of the node.
//!
//! - `args` — the arguments of the `run` subcommand
//! - `start` — builds `CliOverrides` from flags, prepares the settings file and chooses the branch
//! - `key` — the start with a town key
//! - `nokey` — the start without a town key
//! - `invite` — joining by invite inside `run`
//! - `invite_addnet` — adds another network to the node from `run`
//! - `invite_seed` — the peers and sites a network added from the command line starts with
//! - `set` — checks every assignment of `run --set` before the start

mod args;
pub(crate) mod invite;
pub(crate) mod invite_addnet;
mod invite_seed;
mod key;
mod nokey;
mod set;
mod start;

pub(crate) use args::RunArgs;
pub(crate) use start::{prepare_run, resolve_source, run_node_command, StartInput};
