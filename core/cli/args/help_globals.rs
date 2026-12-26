//! Which global options (`--town`, `--json`, `--yes`) the help of each command lists. A command that refuses
//! an option does not list it.

use super::globals::Global;
use Global::{Json, Net, Yes};

/// The global options each command accepts, by command path. A command that is not here accepts none.
/// A group lists the options of all its commands. The lists must match the `Globals::allow` calls of the
/// handlers; a test compares them.
pub(super) const TAKES: &[(&[&str], &[Global])] = &[
    (&["status"], &[Net, Json]),
    (&["invite"], &[Net, Json]),
    (&["leave"], &[Net, Json, Yes]),
    (&["access"], &[Json]),
    (&["config"], &[Net, Json]),
    (&["config", "get"], &[Net, Json]),
    (&["config", "set"], &[Net, Json]),
    (&["vpn"], &[Net, Json]),
    (&["vpn", "on"], &[]),
    (&["vpn", "off"], &[]),
    (&["vpn", "status"], &[Json]),
    (&["vpn", "apps"], &[Net, Json]),
    (&["vpn", "apps", "list"], &[Net, Json]),
    (&["vpn", "apps", "add"], &[Net, Json]),
    (&["vpn", "apps", "remove"], &[Net, Json]),
    (&["member"], &[Net, Json]),
    (&["member", "list"], &[Net, Json]),
    (&["member", "log"], &[Net]),
    (&["member", "admit"], &[Net, Json]),
    (&["member", "exclude"], &[Net, Json]),
    (&["member", "unexclude"], &[Net, Json]),
    (&["member", "block"], &[Net, Json]),
    (&["member", "unblock"], &[Net, Json]),
    (&["member", "admin"], &[Net, Json]),
    (&["town"], &[Net, Json, Yes]),
    (&["town", "list"], &[Json]),
    (&["town", "create"], &[Net, Json]),
    (&["town", "key"], &[Net, Json]),
    (&["town", "inspect"], &[Json]),
    (&["town", "delete"], &[Net, Yes]),
];

/// The global options the command at `path` accepts.
pub(super) fn takes(path: &[String]) -> &'static [Global] {
    TAKES
        .iter()
        .find(|(p, _)| p.iter().eq(path.iter()))
        .map_or(&[], |(_, globals)| globals)
}

/// Hides the global options in the help of every command that refuses them. The command must be built, so
/// that the global options have already reached the subcommands.
pub(super) fn hide_refused_globals(cmd: clap::Command) -> clap::Command {
    hide_below(cmd, &[])
}

fn hide_below(cmd: clap::Command, path: &[String]) -> clap::Command {
    let names: Vec<String> = cmd
        .get_subcommands()
        .map(|c| c.get_name().to_string())
        .filter(|n| n != "help")
        .collect();
    names.iter().fold(cmd, |cmd, name| {
        let here: Vec<String> = path.iter().cloned().chain([name.clone()]).collect();
        cmd.mut_subcommand(name, |sub| hide_below(hide_here(sub, &here), &here))
    })
}

/// Hides the refused options in place. `mut_args` keeps the order of the arguments; `mut_arg` moves the
/// argument to the end and breaks the lookup of the built command.
fn hide_here(sub: clap::Command, here: &[String]) -> clap::Command {
    let takes = takes(here);
    let refused: Vec<&str> = [Net, Json, Yes]
        .into_iter()
        .filter(|g| !takes.contains(g))
        .map(|g| g.id())
        .collect();
    sub.mut_args(|a| match refused.contains(&a.get_id().as_str()) {
        true => a.hide(true),
        false => a,
    })
}

#[cfg(test)]
#[path = "help_globals_tests.rs"]
mod tests;
