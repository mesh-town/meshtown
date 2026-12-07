//! `vpn apps list|add|remove`: the field `tunnel.apps`, read and written the way `config get` and `config set` do.

use serde_json::{json, Value};

use super::cmd::AppsCmd;
use super::plan::{plan, Action, Refusal};
use crate::cli::args::{Global, Globals};
use crate::cli::commands::access::settings_io::Route;
use crate::cli::commands::client::print_json;
use crate::cli::commands::config::{body, place, refusal as set_refusal, write_field};
use crate::cli::exit::UsageError;
use crate::config::config_file::FieldSet;

const APPS: &str = "tunnel.apps";

pub(super) fn run(cmd: AppsCmd, g: &Globals) -> anyhow::Result<()> {
    g.allow("vpn apps", &[Global::Net, Global::Json])?;
    let route = place(g)?;
    let reply = current(&route)?;
    let old = apps_of(&reply);
    match cmd {
        AppsCmd::List => show(&reply, &old, g.json),
        AppsCmd::Add { apps } => change(route, &old, Action::Add(&apps), g),
        AppsCmd::Remove { apps } => change(route, &old, Action::Remove(&apps), g),
    }
}

/// The `config` document of the node, or of the file.
fn current(route: &Route) -> anyhow::Result<Value> {
    match route {
        Route::Live(node) => node.call("GET", &node.net_path("config"), None),
        Route::File(file) => body(file),
    }
}

fn apps_of(reply: &Value) -> Vec<String> {
    let list = reply["config"]["tunnel"]["apps"].as_array();
    let items = list.map(|l| l.iter().filter_map(|a| a.as_str()));
    items
        .map(|i| i.map(String::from).collect())
        .unwrap_or_default()
}

fn mode_of(reply: &Value) -> &str {
    reply["config"]["tunnel"]["apps_mode"]
        .as_str()
        .unwrap_or("all")
}

fn show(reply: &Value, apps: &[String], json: bool) -> anyhow::Result<()> {
    let mode = mode_of(reply);
    match json {
        true => print_json(&json!({"mode": mode, "apps": apps})),
        false => {
            for app in apps {
                println!("{app}");
            }
            println!("mode: {mode}");
        }
    }
    Ok(())
}

fn change(route: Route, old: &[String], action: Action, g: &Globals) -> anyhow::Result<()> {
    let planned = plan(old, action).map_err(refusal)?;
    for note in &planned.notes {
        eprintln!("{note}");
    }
    if planned.list == old {
        return Ok(());
    }
    let set = FieldSet::check(APPS, json!(planned.list)).map_err(set_refusal)?;
    write_field(route, &set, g.json)
}

/// An empty name is wrong input; a name that is not in the list is a plain failure.
fn refusal(why: Refusal) -> anyhow::Error {
    match why {
        Refusal::Empty => anyhow::Error::new(UsageError(why.text())),
        Refusal::Missing(_) => anyhow::anyhow!(why.text()),
    }
}

#[cfg(test)]
#[path = "apps_tests.rs"]
mod tests;
