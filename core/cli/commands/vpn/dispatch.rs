//! The `vpn` group: chooses the handler of the subcommand and runs it.

use super::{apps, off, on, show, VpnArgs, VpnCmd};
use crate::cli::args::Globals;

pub(crate) async fn run(args: VpnArgs, g: &Globals) -> anyhow::Result<()> {
    match args.cmd {
        VpnCmd::On => on::run(g).await,
        VpnCmd::Off => off::run(g).await,
        VpnCmd::Status => show::run(g),
        VpnCmd::Apps(a) => apps::run(a.cmd, g),
    }
}
