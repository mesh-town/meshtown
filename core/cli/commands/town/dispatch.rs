//! The `town` group: chooses the handler of the subcommand and runs it.

use super::{create, delete, inspect, key, list, NetworkArgs, NetworkCmd};
use crate::cli::args::Globals;

pub(crate) async fn run(args: NetworkArgs, g: &Globals) -> anyhow::Result<()> {
    match args.cmd {
        NetworkCmd::List => list::run(g),
        NetworkCmd::Create {
            label,
            show_key,
            raw,
            key_only,
        } => create::run(&label, create::Flags { show_key, raw }, key_only, g),
        NetworkCmd::Key { raw } => key::run(raw, g),
        NetworkCmd::Inspect { text } => inspect::run(&text, g),
        NetworkCmd::Delete => delete::run(g),
    }
}
