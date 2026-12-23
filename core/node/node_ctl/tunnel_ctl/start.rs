//! The start of the tunnel control in the node process.

use std::path::PathBuf;
use std::sync::Arc;

use super::actor::{actor, install};
#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
use super::links::ClientLink as Link;
#[cfg(any(windows, target_os = "macos", target_os = "linux"))]
use super::links::ServiceLink as Link;
use super::links::{NodeRebind, Restart, SavedWish, SystemRoute};
use super::TunnelCtl;
use crate::config::config_file::fields::tunnel_available;
use crate::config::config_file::RunConfig;
#[cfg(any(windows, target_os = "macos", target_os = "linux"))]
use crate::tunnel::elevate::ServiceStart as Elevation;
#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
use crate::tunnel::elevate::SystemElevate as Elevation;

/// What the run's settings say about the tunnel control.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Plan {
    /// Where the helper's token and state files live: beside the settings file.
    pub(super) dir: PathBuf,
    pub(super) socks_port: u16,
    pub(super) proxy_on: bool,
    /// `tunnel.enabled` at the start: a wish to turn the tunnel on (off for `selected` with an empty list).
    pub(super) enabled: bool,
    /// The helper's list at the start (`tunnel.apps` in mode `selected`, empty in mode `all`).
    pub(super) apps: Vec<String>,
    /// `socks.strict` at the start: the helper asks to keep the apps offline while the VPN is on.
    pub(super) hold: bool,
}

/// The plan of a run; `None` without a settings file (nowhere to keep the helper's files).
pub(super) fn start_plan(run_config: &RunConfig) -> Option<Plan> {
    let file = run_config.file_report.path.as_deref()?;
    let process = &run_config.effective_settings.process;
    Some(Plan {
        dir: file.parent()?.to_path_buf(),
        socks_port: process.socks_port,
        proxy_on: process.socks_enabled,
        enabled: process.tunnel_wish(),
        apps: process.helper_apps(),
        hold: process.socks_strict,
    })
}

/// The wish the actor starts with: `tunnel.enabled` counts only where the VPN mode is available; a stale
/// `true` elsewhere stays in the file but turns nothing on.
pub(super) fn start_wish(plan: &Plan, available: bool) -> bool {
    plan.enabled && available
}

/// The controller of a run on the real links, with the proxy as the plan has it.
pub(super) fn controller<T: Restart + SavedWish + Clone + 'static>(
    plan: &Plan,
    node: T,
) -> TunnelCtl<Elevation, Link, NodeRebind<T>, SystemRoute> {
    let ctl = TunnelCtl::new(
        Arc::new(Elevation),
        Link,
        NodeRebind(node.clone()),
        SystemRoute,
        plan.dir.clone(),
        plan.socks_port,
    );
    ctl.set_saved_wish(Arc::new(node));
    ctl.set_proxy(plan.proxy_on);
    ctl.set_apps(plan.apps.clone());
    ctl.set_hold(plan.hold);
    ctl
}

/// Starts the actor once per process, if the run has a settings file. The state file of a helper that died is
/// looked at first, then the wish `tunnel.enabled`. Needs a running tokio runtime.
pub(crate) fn start<T: Restart + SavedWish + Clone + Send + Sync + 'static>(
    run_config: &RunConfig,
    node: T,
) {
    let Some(plan) = start_plan(run_config) else {
        return;
    };
    let (handle, run) = actor(
        Arc::new(controller(&plan, node)),
        start_wish(&plan, tunnel_available()),
    );
    // The handle is the process's one: a node started by a test would take the place of the stub that the
    // tests of the repair route install, and its loop ends with the test's runtime.
    if cfg!(test) {
        return;
    }
    if install(handle) {
        crate::node::output::spawn(run);
    }
}

#[cfg(test)]
#[path = "start_tests.rs"]
mod tests;
