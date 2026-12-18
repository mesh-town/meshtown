//! The `config` command group: the settings file and the settings of a running node.
//!
//! - `cmd` - the command line types.
//! - `path` - `config path`.
//! - `get`, `set` - `config get` and `config set`, on the node or on the file.
//! - `file` - the settings file as the two commands read and write it.
//! - `assign` - the `path=value` text of `--set`.
//! - `dispatch` - runs the handler of the subcommand.

pub(super) mod assign;
mod cmd;
mod dispatch;
mod file;
mod get;
mod path;
mod set;

pub(crate) use cmd::{ConfigArgs, ConfigCmd};
pub(crate) use file::{body, place};
pub(crate) use set::{refusal, write_field};

pub(crate) use dispatch::run;
