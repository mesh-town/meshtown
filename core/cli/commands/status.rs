//! The `status` subcommand: the networks of the running node and whether they are online.

use std::time::{Duration, Instant};

use serde_json::Value;

use super::client::{print_json, Node};
use crate::cli::args::{Global, Globals};
use crate::cli::exit::NotRunning;
use crate::cli::program_name::program_name;
use crate::members::access::reason_text::reason_text;

/// Arguments of `status`.
#[derive(clap::Args)]
pub(crate) struct StatusArgs {
    /// Wait until the first town is online. To wait for another town, add --town. If Mesh Town is not running, wait for it to start.
    #[arg(long)]
    pub(crate) wait_online: bool,
    /// How long to wait for the town, in seconds.
    #[arg(long, value_name = "SECONDS", default_value_t = 60, value_parser = clap::value_parser!(u64).range(1..=3600), requires = "wait_online")]
    pub(crate) timeout: u64,
}

/// What one look at the node means for `--wait-online`.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum WaitStep {
    Done,
    Wait,
    Fail(String),
}

pub(crate) async fn run(args: StatusArgs, g: &Globals) -> anyhow::Result<()> {
    g.allow("status", &[Global::Net, Global::Json])?;
    let node = match args.wait_online {
        true => wait_online(g, args.timeout).await?,
        false => Node::connect(g)?,
    };
    show(&node, g)
}

fn show(node: &Node, g: &Globals) -> anyhow::Result<()> {
    let overview = node.call("GET", "/api/overview", None)?;
    match g.json {
        true => print_json(&overview),
        false => print_lines(&overview, chosen_slot(node)),
    }
    Ok(())
}

/// The slot `--town` picked, `None` for all networks.
fn chosen_slot(node: &Node) -> Option<&str> {
    node.base
        .strip_prefix("/api/net/")
        .filter(|_| node.explicit_net)
}

fn print_lines(overview: &Value, slot: Option<&str>) {
    let nets = shown_nets(overview, slot);
    for line in all_lines(overview, &nets) {
        println!("{line}");
    }
    for line in hint_lines(&nets) {
        eprintln!("{line}");
    }
}

/// The advice lines for stderr: how to join or create a town, and how to invite when the creator is alone.
pub(super) fn hint_lines(nets: &[Value]) -> Vec<String> {
    let prog = program_name();
    let no_town = nets.iter().any(|n| n["id_hex"].is_null()).then(|| {
        [
            format!("You haven't joined a town yet. To join one, run: {prog} join \"<invite>\""),
            format!("To create your own town, run: {prog} town create <name>"),
        ]
    });
    let lonely = nets.iter().any(is_lonely).then(lonely_hint);
    no_town.into_iter().flatten().chain(lonely).collect()
}

/// A town that is offline with nobody else in it: its creator is alone.
fn is_lonely(net: &Value) -> bool {
    net["status"].as_str() == Some("offline") && net["peers_total"].as_u64().unwrap_or(0) == 0
}

/// What to do in a town with nobody else in it.
pub(super) fn lonely_hint() -> String {
    format!(
        "Nobody else is in the town yet. To invite a person, run: {} invite",
        program_name()
    )
}

/// The lines of the networks, then the VPN line when the VPN is on or failed.
pub(super) fn all_lines(overview: &Value, nets: &[Value]) -> Vec<String> {
    let vpn = super::vpn::summary_line(overview);
    status_lines(nets).into_iter().chain(vpn).collect()
}

fn shown_nets(overview: &Value, slot: Option<&str>) -> Vec<Value> {
    let all = overview["nets"].as_array().map_or(&[][..], Vec::as_slice);
    let wanted = |n: &&Value| slot.is_none_or(|s| n["id"].as_str() == Some(s));
    all.iter().filter(wanted).cloned().collect()
}

/// One tab-separated line per network: the label, the status, the peers online, then `exit` and `proxy` when set.
/// A network an admin removed this computer from has a `Removed by an admin:` line under it.
pub(super) fn status_lines(nets: &[Value]) -> Vec<String> {
    let lines = |n| std::iter::once(status_line(n)).chain(excluded_line(n));
    nets.iter().flat_map(lines).collect()
}

/// `Removed by an admin: <reason>` when `excluded_by` is a string (an admin removed the computer); nothing for a
/// computer that left, one dropped by the failures of its peers, or a node that does not send the key.
fn excluded_line(net: &Value) -> Option<String> {
    net["excluded_by"].as_str()?;
    let reason = net["excluded_reason"].as_str().and_then(reason_text);
    Some(format!(
        "Removed by an admin: {}",
        reason.as_deref().unwrap_or("no reason given")
    ))
}

fn status_line(net: &Value) -> String {
    let label = net["label"].as_str().unwrap_or("(no town)");
    let status = match is_lonely(net) {
        true => "only you",
        false => net["status"].as_str().unwrap_or("unknown"),
    };
    let online = net["peers_online"].as_u64().unwrap_or(0);
    let total = net["peers_total"].as_u64().unwrap_or(0);
    let flags = [("exit_enabled", "exit"), ("proxy", "proxy")]
        .into_iter()
        .filter(|(key, _)| net[*key].as_bool() == Some(true))
        .map(|(_, word)| format!("\t{word}"))
        .collect::<String>();
    format!("{label}\t{status}\t{online}/{total} others online{flags}")
}

/// Looks at the node once: is the wanted network online, still coming up, or never going to be.
pub(super) fn wait_step(nets: Result<&Value, &anyhow::Error>, slot: Option<&str>) -> WaitStep {
    match nets {
        Err(e) if e.chain().any(|c| c.is::<NotRunning>()) => WaitStep::Wait,
        Err(e) => WaitStep::Fail(e.to_string()),
        Ok(nets) => net_step(nets, slot),
    }
}

fn net_step(nets: &Value, slot: Option<&str>) -> WaitStep {
    let list = nets["nets"].as_array().map_or(&[][..], Vec::as_slice);
    let net = list
        .iter()
        .find(|n| slot.is_none_or(|s| n["id"].as_str() == Some(s)));
    match net {
        Some(n) if n["id_hex"].is_null() => WaitStep::Fail("no town to wait for".into()),
        Some(n) if n["status"].as_str() == Some("online") => WaitStep::Done,
        Some(_) => WaitStep::Wait,
        None => WaitStep::Fail("no town to wait for".into()),
    }
}

/// Polls once a second until the network is online. A node that never answered is `NotRunning`.
async fn wait_online(g: &Globals, seconds: u64) -> anyhow::Result<Node> {
    let deadline = Instant::now() + Duration::from_secs(seconds);
    let mut seen = Seen::default();
    loop {
        let looked = Node::connect(g);
        let slot = looked.as_ref().ok().and_then(chosen_slot);
        match wait_step(looked.as_ref().map(|n| &n.nets), slot) {
            WaitStep::Done => return looked,
            WaitStep::Fail(why) => anyhow::bail!(why),
            WaitStep::Wait => seen.note(looked),
        }
        if Instant::now() >= deadline {
            return Err(seen.timed_out(seconds));
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}

/// What the polling saw so far: the status of the network, or why the node did not answer.
#[derive(Default)]
struct Seen {
    status: Option<String>,
    lonely: bool,
    refused: Option<anyhow::Error>,
}

impl Seen {
    fn note(&mut self, looked: anyhow::Result<Node>) {
        match looked {
            Ok(node) => {
                self.lonely = is_lonely_in(&node);
                self.status = Some(status_text(&node));
            }
            Err(e) => self.refused = Some(e),
        }
    }

    fn timed_out(self, seconds: u64) -> anyhow::Error {
        match (self.status, self.refused) {
            (None, Some(e)) => e,
            (status, _) => {
                let base = format!(
                    "The town is not online after {seconds} seconds. Its status is {}.",
                    status.unwrap_or_else(|| "unknown".into())
                );
                match self.lonely {
                    true => anyhow::anyhow!("{base} {}", lonely_hint()),
                    false => anyhow::anyhow!(base),
                }
            }
        }
    }
}

fn is_lonely_in(node: &Node) -> bool {
    let slot = chosen_slot(node);
    let nets = node.nets["nets"].as_array().map_or(&[][..], Vec::as_slice);
    let mut found = nets
        .iter()
        .filter(|n| slot.is_none_or(|s| n["id"].as_str() == Some(s)));
    found.next().is_some_and(is_lonely)
}

fn status_text(node: &Node) -> String {
    let slot = chosen_slot(node);
    let nets = node.nets["nets"].as_array().map_or(&[][..], Vec::as_slice);
    let net = nets
        .iter()
        .find(|n| slot.is_none_or(|s| n["id"].as_str() == Some(s)));
    net.and_then(|n| n["status"].as_str())
        .unwrap_or("unknown")
        .to_string()
}

#[cfg(test)]
#[path = "status_tests.rs"]
mod tests;
