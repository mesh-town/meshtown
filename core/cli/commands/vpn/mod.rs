//! The `vpn` group: the VPN settings from the console.
//!
//! - `cmd` - the command line types.
//! - `plan` - the change of the app list, without input or output.
//! - `apps` - `vpn apps list|add|remove`, on the node or on the settings file.
//! - `on`, `off`, `status` - `vpn on|off|status`.
//! - `switch` - the order of the steps of `vpn on`; `wait` - the wait for the new state.
//! - `guard`, `session`, `route` - the refusal of `vpn on` in an SSH session (Linux).
//! - `show` — the text of `vpn status` and of the VPN line in `status`
//! - `dispatch` - runs the handler of the subcommand.

mod apps;
mod cmd;
mod dispatch;
mod guard;
mod off;
mod on;
mod plan;
mod route;
mod session;
mod show;
mod switch;
mod wait;

pub(crate) use guard::check_session;
pub(crate) use show::summary_line;

pub(crate) use cmd::{VpnArgs, VpnCmd};

pub(crate) use dispatch::run;
