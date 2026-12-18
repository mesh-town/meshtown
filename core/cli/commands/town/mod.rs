//! The `town` command group: the towns of this computer and their keys.
//!
//! - `cmd` - the command line types.
//! - `list`, `create`, `key`, `inspect`, `delete` - the actions on a running node.
//! - `key_only` - `create --key-only`, which needs no node.
//! - `key_form` - the one conversion of a key into its machine form.
//! - `dispatch` - runs the handler of the subcommand.

mod cmd;
mod create;
mod delete;
mod dispatch;
mod inspect;
mod key;
mod key_form;
mod key_only;
mod list;

pub(crate) use cmd::{NetworkArgs, NetworkCmd};

pub(crate) use dispatch::run;
