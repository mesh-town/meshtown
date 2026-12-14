//! `vpn status` and the VPN line of `status`: the `tunnel` block of the node in words.

use serde_json::{json, Value};

use super::wait::status_of;
use crate::cli::args::{Global, Globals};
use crate::cli::commands::client::{print_json, Node};

pub(super) fn run(g: &Globals) -> anyhow::Result<()> {
    g.allow("vpn status", &[Global::Json])?;
    let node = Node::connect(g)?;
    let state = node.call("GET", "/api/state", None)?;
    let config = node.call("GET", &node.net_path("config"), None)?;
    let view = view_of(&state, &config);
    match g.json {
        true => print_json(&view),
        false => lines(&view).iter().for_each(|l| println!("{l}")),
    }
    Ok(())
}

/// The block of the node plus `available` and `reason`. A node without a block is off.
pub(super) fn view_of(state: &Value, config: &Value) -> Value {
    let off = json!({"enabled": false, "status": "off", "iface": null, "error": null, "hold_error": null});
    let mut view = state.get("tunnel").cloned().unwrap_or(off);
    let tunnel = &config["config"]["tunnel"];
    view["available"] = json!(tunnel["available"].as_bool().unwrap_or(false));
    view["reason"] = json!(tunnel["reason"].as_str().unwrap_or(""));
    view
}

/// The lines for a person.
pub(super) fn lines(view: &Value) -> Vec<String> {
    let status = status_of(view);
    let head = match view["iface"].as_str() {
        Some(iface) => format!("VPN: {status} (the node uses {iface})"),
        None => format!("VPN: {status}"),
    };
    let notes = [
        ("Error", view["error"].as_str()),
        ("Service error", view["hold_error"].as_str()),
    ];
    let shown = notes
        .iter()
        .filter_map(|(k, v)| Some(format!("{k}: {}", (*v)?)));
    let reason = view["reason"].as_str().filter(|r| !r.is_empty());
    let why = (view["available"] == json!(false))
        .then(|| format!("Not available: {}", reason.unwrap_or("no reason given")));
    std::iter::once(head).chain(shown).chain(why).collect()
}

/// The VPN line of `status`: only when the block is there and the VPN is on or failed.
pub(crate) fn summary_line(overview: &Value) -> Option<String> {
    let block = overview.get("tunnel").filter(|b| b.is_object())?;
    let status = status_of(block);
    let wanted = block["enabled"] == json!(true) || status != "off";
    let error = block["error"].as_str().map(|e| format!("\t{e}"));
    wanted.then(|| format!("VPN\t{status}{}", error.unwrap_or_default()))
}

#[cfg(test)]
#[path = "show_tests.rs"]
mod tests;
