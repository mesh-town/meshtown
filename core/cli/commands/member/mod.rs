//! The `member` group: the members of a network and what an admin does with them.
//!
//! - `cmd` - the command line types.
//! - `resolve` - which member a name or the start of an id points at.
//! - `list` - `member list`: the table and the hints.
//! - `log` - `member log`: the log of a member on stdout.
//! - `act` - the actions on one member: the request and the words of the result.
//! - `still_removed` - the error when a member stays removed after `unexclude`.
//! - `open_invites` - the line after a removal about the invites that still work.
//! - `dispatch` - runs the handler of the subcommand.

mod act;
mod cmd;
mod dispatch;
mod list;
mod log;
mod open_invites;
mod resolve;
mod still_removed;

pub(crate) use cmd::MemberArgs;

pub(crate) use dispatch::run;
