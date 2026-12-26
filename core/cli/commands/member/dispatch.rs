//! The `member` group: chooses the handler of the subcommand and runs it.

use super::cmd::MemberCmd;
use super::list::{head, hints, rows};
use super::{act, log, MemberArgs};
use crate::cli::args::{Global, Globals};
use crate::cli::commands::client::{print_json, print_table, Node};

pub(crate) async fn run(args: MemberArgs, g: &Globals) -> anyhow::Result<()> {
    let command = format!("member {}", args.cmd.verb());
    g.allow(&command, allowed(&args.cmd))?;
    act::reason_of(&args.cmd)?;
    let node = Node::connect(g)?;
    let reply = node.call("GET", &node.net_path("members"), None)?;
    match args.cmd.member() {
        None => show(&reply, g),
        Some(wanted) if matches!(args.cmd, MemberCmd::Log { .. }) => {
            log::run(&node, wanted, &reply)
        }
        Some(wanted) => act::run(&node, &args.cmd, wanted, &reply, g),
    }
}

/// The log is plain text: it has no JSON form.
fn allowed(cmd: &MemberCmd) -> &'static [Global] {
    match cmd {
        MemberCmd::Log { .. } => &[Global::Net],
        _ => &[Global::Net, Global::Json],
    }
}

fn show(reply: &serde_json::Value, g: &Globals) -> anyhow::Result<()> {
    match g.json {
        true => print_json(reply),
        false => print_list(reply),
    }
    Ok(())
}

fn print_list(reply: &serde_json::Value) {
    print_table(&head(reply), &rows(reply));
    hints(reply).iter().for_each(|h| eprintln!("{h}"));
}
