//! The `invite` subcommand: prints a single-use invite to the network.

use super::client::{print_json, query_escape, Node};
use crate::cli::args::{Global, Globals};

/// Arguments of `invite`.
#[derive(clap::Args)]
pub(crate) struct InviteArgs {
    /// A note about who the invite is for. On the Mesh Town page, admins see the note in "Pending invites" and next to the member who joins with this invite.
    #[arg(long = "for", value_name = "NOTE")]
    pub(crate) note: Option<String>,
}

pub(crate) async fn run(args: InviteArgs, g: &Globals) -> anyhow::Result<()> {
    g.allow("invite", &[Global::Net, Global::Json])?;
    let node = Node::connect(g)?;
    let reply = ask_invite(&node, args.note.as_deref())?;
    match g.json {
        true => print_json(&reply),
        false => print_invite(&reply)?,
    }
    Ok(())
}

/// Asks the node for a new invite.
fn ask_invite(node: &Node, note: Option<&str>) -> anyhow::Result<serde_json::Value> {
    node.call("POST", &invite_path(node, note), None)
}

/// `{base}/network/invite`, with the note as `for` when there is one.
fn invite_path(node: &Node, note: Option<&str>) -> String {
    let path = node.net_path("network/invite");
    match note {
        Some(note) => format!("{path}?for={}", query_escape(note)),
        None => path,
    }
}

fn print_invite(reply: &serde_json::Value) -> anyhow::Result<()> {
    let invite = reply["invite"]
        .as_str()
        .ok_or_else(|| anyhow::anyhow!("the reply has no invite"))?;
    println!("{invite}");
    eprintln!("The invite works once and is valid for 24 hours. Send it to one person.");
    Ok(())
}

#[cfg(test)]
#[path = "invite_tests.rs"]
mod tests;
