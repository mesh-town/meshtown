//! The `access` command group: who can reach the node page and the proxy, and from which networks.
//!
//! - `cmd` - the command line types.
//! - `show` - `access` without an action.
//! - `mode` - `access page` and `access proxy`.
//! - `ifaces` - `access ifaces`.
//! - `settings_io` - the choice between the node and the settings file, and the file edit.
//! - `dispatch` - runs the handler of the subcommand.

mod cmd;
mod dispatch;
mod ifaces;
mod mode;
pub(crate) mod settings_io;
mod show;

pub(crate) use cmd::{parse_access, AccessArgs, AccessCmd};

pub(crate) use dispatch::run;
