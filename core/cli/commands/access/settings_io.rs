//! Shared input and output of the `access` commands: the file edit used when no node is running and the
//! choice between the node and the file.

use std::path::{Path, PathBuf};

use crate::cli::args::Globals;
use crate::cli::commands::client::{Node, Target};
use crate::cli::exit::NotRunning;
use crate::config::config_file::{
    self, LoadedConfigFile, ParsedConfigFile, SaveError, SecretRead, Settings,
};
use crate::node::output::NET_NAME;

/// Whether the reply of a settings write lists one of the `names` among the fields that wait for a restart.
pub(super) fn restart_needed(reply: &serde_json::Value, names: &[&str]) -> bool {
    let pending = reply["restart_pending"].as_array();
    pending.is_some_and(|list| {
        list.iter()
            .any(|p| p.as_str().is_some_and(|name| names.contains(&name)))
    })
}

/// Whether the reply says the node runs without the proxy because it was started with `--no-socks`.
pub(super) fn proxy_off(reply: &serde_json::Value) -> bool {
    reply["proxy_off"].as_bool().unwrap_or(false)
}

/// The sentence for a proxy setting saved on a node that runs without the proxy.
pub(super) const PROXY_OFF_NOTE: &str =
    "the proxy is off on this computer, so the setting applies only when Mesh Town starts with the proxy on";

/// The advice while the node is starting or stopping: the write may not be visible to its restart check yet.
pub(super) fn run_again() -> anyhow::Error {
    anyhow::anyhow!("{NET_NAME} is restarting. Run the command again in a few seconds.")
}

/// Fails with the advice to run the command again while the node is starting or stopping.
pub(super) fn refuse_while_restarting(node: &Node) -> anyhow::Result<()> {
    let state = node.call("GET", &node.net_path("state"), None)?;
    match state["node"]["status"].as_str() {
        Some("starting" | "stopping") => Err(run_again()),
        _ => Ok(()),
    }
}

/// The settings file that `--config` or the standard place names; none is an error with the reason.
pub(crate) fn settings_path(g: &Globals) -> anyhow::Result<PathBuf> {
    let target = Target::resolve(g.config.clone(), g.web_port).map_err(anyhow::Error::msg)?;
    Ok(target.path)
}

/// Whether a failed connection means "no node on the page port" (and only that).
pub(crate) fn node_is_absent(e: &anyhow::Error) -> bool {
    e.chain().any(|c| c.downcast_ref::<NotRunning>().is_some())
}

/// Where a command acts: on the running node, or on the settings file when no node answers.
pub(crate) enum Route {
    Live(Node),
    File(PathBuf),
}

/// The settings file comes first (no place for one is an error), then the node; only "no node on the
/// port" falls back to the file, every other refusal, a wrong token included, is the answer.
pub(crate) fn route(g: &Globals) -> anyhow::Result<Route> {
    let path = settings_path(g)?;
    match Node::connect(g) {
        Ok(node) => Ok(Route::Live(node)),
        Err(e) if node_is_absent(&e) => Ok(Route::File(path)),
        Err(e) => Err(e),
    }
}

/// Reads the settings file; a missing or damaged one is an error that says what to do.
pub(crate) fn load(path: &Path, what: &str) -> anyhow::Result<ParsedConfigFile> {
    match config_file::load_config_file(path) {
        LoadedConfigFile::Parsed(p) => Ok(p),
        LoadedConfigFile::Absent => {
            anyhow::bail!(
                "There is no settings file. Start {NET_NAME} once. Then change the {what}."
            )
        }
        LoadedConfigFile::Unreadable(why) | LoadedConfigFile::Invalid(why) => {
            anyhow::bail!("Mesh Town cannot use the settings file: {why}")
        }
    }
}

/// Reads the file, changes the settings and writes them back, checking that nobody wrote in between;
/// a write that lost the race is redone once on the fresh file.
/// A missing file is not created: a node that never started has no key to protect it.
pub(crate) fn edit_file(
    path: &Path,
    what: &str,
    mut f: impl FnMut(&mut Settings),
) -> anyhow::Result<()> {
    if write_edit(path, what, &mut f)? {
        return Ok(());
    }
    match write_edit(path, what, &mut f)? {
        true => Ok(()),
        false => anyhow::bail!(
            "Another program changed the settings file while Mesh Town was saving it. Try again."
        ),
    }
}

/// One read-change-write round; `false` means the file changed in between.
fn write_edit(path: &Path, what: &str, f: &mut dyn FnMut(&mut Settings)) -> anyhow::Result<bool> {
    let parsed = load(path, what)?;
    let SecretRead::Valid(secret) = parsed.secret else {
        anyhow::bail!(
            "The settings file has no valid key for this computer. Start {NET_NAME} once."
        )
    };
    let mut settings = parsed.settings;
    f(&mut settings);
    let now = crate::cli::commands::now_unix();
    match config_file::save_config_file(path, Some(parsed.rev), now, &secret, &settings) {
        Ok(_) => Ok(true),
        Err(SaveError::StaleRev(_)) => Ok(false),
        Err(e) => Err(anyhow::anyhow!(
            "Mesh Town could not save the settings file: {e:?}"
        )),
    }
}

#[cfg(test)]
#[path = "settings_io_tests.rs"]
mod tests;
