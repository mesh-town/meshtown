//! The `access` group: chooses the handler of the subcommand and runs it.

use super::{ifaces, mode, show, AccessArgs, AccessCmd};
use crate::cli::args::Globals;

pub(crate) async fn run(args: AccessArgs, g: &Globals) -> anyhow::Result<()> {
    match args.cmd {
        None => show::run(g),
        Some(AccessCmd::Page { mode }) => mode::page(mode, g),
        Some(AccessCmd::Proxy { mode }) => mode::proxy(mode, g),
        Some(AccessCmd::Ifaces { names, if_unset }) => ifaces::run(names, if_unset, g),
    }
}
