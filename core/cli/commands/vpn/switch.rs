//! The steps of `vpn on` in their order. Each step is a call of `Steps`, so a test sees what is done and in which
//! order, and a refusal stops the steps after it.

use crate::cli::program_name::program_name;

/// What the node says before the change.
pub(super) struct Facts {
    /// The version of the running node.
    pub(super) version: String,
    /// `tunnel.available` and, when it is not, `tunnel.reason`.
    pub(super) available: bool,
    pub(super) reason: String,
    /// The status of the VPN now.
    pub(super) status: String,
    /// `tunnel.apps_mode` is `selected` and `tunnel.apps` is empty: the VPN would carry no application.
    pub(super) no_apps: bool,
}

/// The calls that `vpn on` makes.
pub(super) trait Steps {
    /// Asks the node.
    fn facts(&mut self) -> anyhow::Result<Facts>;
    /// Refuses a session that the VPN can cut off (Linux).
    fn session(&mut self) -> anyhow::Result<()>;
    /// Makes sure the service runs (Linux).
    fn service(&mut self) -> anyhow::Result<()>;
    /// Sends `tunnel.enabled = true` to the node.
    fn enable(&mut self) -> anyhow::Result<()>;
}

/// What the steps did.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Outcome {
    /// The VPN was on: nothing changed.
    AlreadyOn,
    /// The node got the wish; `first` is the status before it.
    Enabled { first: String },
}

/// The steps of `vpn on`; `own` is the version of this program.
pub(super) fn switch_on(steps: &mut impl Steps, own: &str) -> anyhow::Result<Outcome> {
    let facts = steps.facts()?;
    same_version(&facts.version, own)?;
    is_available(&facts)?;
    if facts.status == "on" {
        return Ok(Outcome::AlreadyOn);
    }
    no_apps(&facts)?;
    steps.session()?;
    steps.service()?;
    steps.enable()?;
    Ok(Outcome::Enabled {
        first: facts.status,
    })
}

fn same_version(node: &str, own: &str) -> anyhow::Result<()> {
    anyhow::ensure!(
        node == own,
        "The running Mesh Town is version {node}, and this program is version {own}. Restart Mesh Town, then run `{} vpn on` again.",
        program_name()
    );
    Ok(())
}

fn no_apps(facts: &Facts) -> anyhow::Result<()> {
    anyhow::ensure!(
        !facts.no_apps,
        "The VPN is set to carry the selected apps, and the list of apps is empty. To add an app, run `{} vpn apps add <APP>`.",
        program_name()
    );
    Ok(())
}

fn is_available(facts: &Facts) -> anyhow::Result<()> {
    match (facts.available, facts.reason.is_empty()) {
        (true, _) => Ok(()),
        (false, true) => anyhow::bail!("The VPN is not available on this computer."),
        (false, false) => anyhow::bail!("{}", facts.reason),
    }
}

#[cfg(test)]
#[path = "switch_tests.rs"]
mod tests;
