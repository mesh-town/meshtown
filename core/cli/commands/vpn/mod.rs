//! The `vpn` group: the VPN settings from the console.
//!
//! - `cmd` - the command line types.
//! - `plan` - the change of the app list, without input or output.
//! - `apps` - `vpn apps list|add|remove`, on the node or on the settings file.

mod apps;
mod cmd;
mod plan;

pub(crate) use cmd::{VpnArgs, VpnCmd};

use crate::cli::args::Globals;

pub(crate) async fn run(args: VpnArgs, g: &Globals) -> anyhow::Result<()> {
    match args.cmd {
        VpnCmd::Apps(a) => apps::run(a.cmd, g),
    }
}
