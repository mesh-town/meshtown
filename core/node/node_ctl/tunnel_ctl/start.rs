//! The start of the tunnel control in the node process.

use std::path::PathBuf;
use std::sync::Arc;

use super::actor::{actor, install};
use super::links::{ClientLink, NodeRebind, SystemRoute};
use super::TunnelCtl;
use crate::config::config_file::RunConfig;
use crate::node::node_ctl::NodeCtl;
use crate::tunnel::elevate::SystemElevate;

/// What the run's settings say about the tunnel control.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Plan {
    /// Where the helper's token and state files live: beside the settings file.
    pub(super) dir: PathBuf,
    pub(super) socks_port: u16,
    pub(super) proxy_on: bool,
    /// `tunnel.enabled` at the start: a wish to turn the tunnel on.
    pub(super) enabled: bool,
}

/// The plan of a run; `None` without a settings file (nowhere to keep the helper's files).
pub(super) fn start_plan(run_config: &RunConfig) -> Option<Plan> {
    let file = run_config.file_report.path.as_deref()?;
    let process = &run_config.effective_settings.process;
    Some(Plan {
        dir: file.parent()?.to_path_buf(),
        socks_port: process.socks_port,
        proxy_on: process.socks_enabled,
        enabled: process.tunnel_enabled,
    })
}

/// Starts the actor once per process, if the run has a settings file. The state file of a helper that died is
/// looked at first, then the wish `tunnel.enabled`. Needs a running tokio runtime.
pub(crate) fn start(run_config: &RunConfig, node: Arc<NodeCtl>) {
    // The handle is the process's one: a node started by a test would take the place of the stub that the
    // tests of the repair route install, and its loop ends with the test's runtime.
    if cfg!(test) {
        return;
    }
    let Some(plan) = start_plan(run_config) else {
        return;
    };
    let ctl = TunnelCtl::new(
        Arc::new(SystemElevate),
        ClientLink,
        NodeRebind(node),
        SystemRoute,
        plan.dir,
        plan.socks_port,
    );
    ctl.set_proxy(plan.proxy_on);
    let (handle, run) = actor(Arc::new(ctl), plan.enabled);
    if install(handle) {
        crate::node::output::spawn(run);
    }
}

#[cfg(test)]
#[path = "start_tests.rs"]
mod tests;
