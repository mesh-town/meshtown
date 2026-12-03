//! `town delete`: deletes the network for all its members (admins only).

use serde_json::json;

use crate::cli::args::{Global, Globals};
use crate::cli::commands::client::Node;

pub(super) fn run(g: &Globals) -> anyhow::Result<()> {
    g.allow("town delete", &[Global::Net, Global::Yes])?;
    g.require_yes("town delete")?;
    let node = Node::connect(g)?;
    node.require_net("town delete")?;
    node.call(
        "POST",
        &node.net_path("network/delete"),
        Some(&json!({"confirm": true})),
    )?;
    eprintln!("Mesh Town deleted the town for everyone.");
    Ok(())
}
