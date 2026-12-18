//! The `config` group: chooses the handler of the subcommand and runs it.

use super::{get, path, set, ConfigArgs, ConfigCmd};
use crate::cli::args::Globals;

pub(crate) async fn run(args: ConfigArgs, g: &Globals) -> anyhow::Result<()> {
    match args.cmd {
        ConfigCmd::Path => path::run(g),
        ConfigCmd::Get { path } => get::run(path.as_deref(), g),
        ConfigCmd::Set { path, value } => set::run(&path, &value, g),
    }
}
