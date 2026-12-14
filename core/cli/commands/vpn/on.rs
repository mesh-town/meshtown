//! `vpn on`: the node, the session, the service, then the wish `tunnel.enabled = true` and the wait.

use serde_json::{json, Value};

use super::guard::check_session;
use super::switch::{switch_on, Facts, Outcome, Steps};
use super::wait::{until, Goal};
use crate::cli::args::Globals;
use crate::cli::commands::client::Node;

pub(super) async fn run(g: &Globals) -> anyhow::Result<()> {
    g.allow("vpn on", &[])?;
    let node = Node::connect(g)?;
    let mut live = Live { node: &node };
    match switch_on(&mut live, env!("CARGO_PKG_VERSION"))? {
        Outcome::AlreadyOn => eprintln!("The VPN is on already."),
        Outcome::Enabled { first } => {
            until(&node, Goal::On, &first).await?;
            eprintln!("The VPN is on.");
        }
    }
    Ok(())
}

/// The steps on a running node.
struct Live<'a> {
    node: &'a Node,
}

impl Steps for Live<'_> {
    fn facts(&mut self) -> anyhow::Result<Facts> {
        let state = self.node.call("GET", "/api/state", None)?;
        let config = self.node.call("GET", &self.node.net_path("config"), None)?;
        Ok(facts_of(&state, &config))
    }

    fn session(&mut self) -> anyhow::Result<()> {
        check_session()
    }

    fn service(&mut self) -> anyhow::Result<()> {
        ensure_service()
    }

    fn enable(&mut self) -> anyhow::Result<()> {
        let patch = json!({"tunnel": {"enabled": true}});
        self.node.put_config(&patch).map(|_| ())
    }
}

/// What the replies of the node say.
pub(super) fn facts_of(state: &Value, config: &Value) -> Facts {
    let tunnel = &config["config"]["tunnel"];
    Facts {
        version: state["node"]["version"].as_str().unwrap_or("").to_string(),
        available: tunnel["available"].as_bool().unwrap_or(false),
        reason: tunnel["reason"].as_str().unwrap_or("").to_string(),
        status: state["tunnel"]["status"]
            .as_str()
            .unwrap_or("off")
            .to_string(),
        no_apps: tunnel["apps_mode"] == "selected"
            && tunnel["apps"].as_array().is_none_or(|l| l.is_empty()),
    }
}

/// Linux: the service must run, and `sudo` installs it in this terminal when it does not.
#[cfg(all(feature = "tunnel", target_os = "linux"))]
fn ensure_service() -> anyhow::Result<()> {
    use crate::tunnel::elevate::{ensure_service, ElevateError};
    let handle = tokio::runtime::Handle::current();
    ensure_service(&handle).map_err(|e| match e {
        ElevateError::Os(why) => anyhow::anyhow!(why.to_string()),
        other => anyhow::anyhow!(other.to_string()),
    })
}

/// The other systems have a service that the page installs.
#[cfg(not(all(feature = "tunnel", target_os = "linux")))]
fn ensure_service() -> anyhow::Result<()> {
    Ok(())
}

#[cfg(test)]
#[path = "on_tests.rs"]
mod tests;
