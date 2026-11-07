//! The start of the tunnel control in the node process.

use std::sync::Arc;

use super::actor::{actor, install};
use super::links::{ClientLink, NodeRebind, SystemRoute};
use super::TunnelCtl;
use crate::config::config_file::RunConfig;
use crate::node::node_ctl::NodeCtl;
use crate::tunnel::elevate::SystemElevate;

/// Starts the actor once per process, if the run has a settings file (the helper's token and state files live
/// beside it). The setting `tunnel.enabled` at the start is a wish to turn the tunnel on; the state file of a
/// helper that died is looked at first. Needs a running tokio runtime.
pub(crate) fn start(run_config: &RunConfig, node: Arc<NodeCtl>) {
    // The handle is the process's one: a node started by a test would take the place of the stub that the
    // tests of the repair route install, and its loop ends with the test's runtime.
    if cfg!(test) {
        return;
    }
    let Some(dir) = run_config
        .file_report
        .path
        .as_deref()
        .and_then(|p| p.parent())
    else {
        return;
    };
    let process = &run_config.effective_settings.process;
    let ctl = TunnelCtl::new(
        Arc::new(SystemElevate),
        ClientLink,
        NodeRebind(node),
        SystemRoute,
        dir.to_path_buf(),
        process.socks_port,
    );
    ctl.set_proxy(process.socks_enabled);
    let (handle, run) = actor(Arc::new(ctl), process.tunnel_enabled);
    if install(handle) {
        crate::node::output::spawn(run);
    }
}
