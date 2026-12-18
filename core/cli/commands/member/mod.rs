//! The `member` group: the members of a network and what an admin does with them.
//!
//! - `cmd` - the command line types.
//! - `resolve` - which member a name or the start of an id points at.
//! - `list` - `member list`: the table and the hints.
//! - `act` - the actions on one member: the request and the words of the result.
//! - `dispatch` - runs the handler of the subcommand.

mod act;
mod cmd;
mod dispatch;
mod list;
mod resolve;

pub(crate) use cmd::MemberArgs;

pub(crate) use dispatch::run;
