//! `vpn off`: `tunnel.enabled = false` on the node, or in the settings file with the service told to let go.

use serde_json::json;

use super::wait::{block_of, status_of, until, Goal};
use crate::cli::args::Globals;
use crate::cli::commands::access::settings_io::Route;
use crate::cli::commands::client::Node;
use crate::cli::commands::config::{place, write_field};
use crate::config::config_file::FieldSet;

pub(super) async fn run(g: &Globals) -> anyhow::Result<()> {
    g.allow("vpn off", &[])?;
    match place(g)? {
        Route::Live(node) => live(&node).await,
        route @ Route::File(_) => in_file(route),
    }
}

async fn live(node: &Node) -> anyhow::Result<()> {
    let first = status_of(&block_of(node)?).to_string();
    node.put_config(&json!({"tunnel": {"enabled": false}}))?;
    until(node, Goal::Off, &first).await?;
    eprintln!("The VPN is off.");
    Ok(())
}

/// No node: the file gets the wish, then the service lets go of the closed network of the apps.
fn in_file(route: Route) -> anyhow::Result<()> {
    let set = FieldSet::check("tunnel.enabled", json!(false))
        .map_err(crate::cli::commands::config::refusal)?;
    write_field(route, &set, false)?;
    release_after(installed(), ask_release)
}

/// Asks `release` when the service is installed; its refusal is the failure of the command.
pub(super) fn release_after(
    installed: bool,
    release: impl FnOnce() -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    if !installed {
        return Ok(());
    }
    release().map_err(|e| anyhow::anyhow!("The VPN service did not let go of the network: {e}"))
}

#[cfg(all(
    feature = "tunnel",
    any(windows, target_os = "macos", target_os = "linux")
))]
fn installed() -> bool {
    crate::tunnel::elevate::service_installed()
}

#[cfg(not(all(
    feature = "tunnel",
    any(windows, target_os = "macos", target_os = "linux")
)))]
fn installed() -> bool {
    false
}

/// Asks the service for `release` on a thread and runtime of its own: the command runs inside a runtime.
#[cfg(all(
    feature = "tunnel",
    any(windows, target_os = "macos", target_os = "linux")
))]
fn ask_release() -> anyhow::Result<()> {
    use crate::tunnel::{client::Cmd, elevate::service_ask};
    std::thread::scope(|scope| {
        let work = scope.spawn(|| {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?;
            rt.block_on(service_ask(Cmd::Release)).map(|_| ())
        });
        work.join()
            .unwrap_or_else(|_| Err(anyhow::anyhow!("the request to the service stopped")))
    })
}

#[cfg(not(all(
    feature = "tunnel",
    any(windows, target_os = "macos", target_os = "linux")
)))]
fn ask_release() -> anyhow::Result<()> {
    Ok(())
}

#[cfg(test)]
#[path = "off_tests.rs"]
mod tests;
