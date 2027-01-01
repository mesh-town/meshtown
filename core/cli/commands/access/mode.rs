//! `access page <mode>` and `access proxy <mode>`: who can reach the page and the proxy. A running node takes
//! the change through `PUT /api/config`; without a node the settings file is edited.

use serde_json::{json, Value};

use super::settings_io::{
    edit_file, proxy_off, refuse_while_restarting, restart_needed, route, run_again, Route,
    PROXY_OFF_NOTE,
};
use crate::cli::args::Globals;
use crate::cli::commands::client::{ApiError, Node};
use crate::cli::program_name::program_name;
use crate::config::config_file::{ListenAccess, Settings};
use crate::node::output::NET_NAME;

/// One of the two settings this command changes.
pub(super) struct Field {
    /// The word in messages: "page" or "proxy".
    label: &'static str,
    section: &'static str,
    /// What the local network can do, for the warning about `localnet`.
    risk: &'static str,
    /// The path the node names in `restart_pending`.
    path: &'static str,
    set: fn(&mut Settings, ListenAccess),
}

const PAGE: Field = Field {
    label: "page",
    section: "web",
    risk: "The page does not encrypt the connection. On a network that you do not trust, other people can read your password.",
    path: "web.access",
    set: |s, m| s.process.web_access = m,
};

const PROXY: Field = Field {
    label: "proxy",
    section: "socks",
    risk: "The proxy has no password. Any device in the local network can use it.",
    path: "socks.access",
    set: |s, m| s.process.socks_access = m,
};

/// The settings patch that touches only this field.
pub(super) fn patch(field: &Field, mode: ListenAccess) -> Value {
    json!({ field.section: { "access": mode.as_str() } })
}

pub(super) fn page(mode: ListenAccess, g: &Globals) -> anyhow::Result<()> {
    g.allow("access page", &[])?;
    match route(g)? {
        Route::File(path) => {
            offline(&path, &PAGE, mode)?;
            mark_chosen_beside(&path);
            Ok(())
        }
        Route::Live(node) => page_live(&node, mode),
    }?;
    warn_localnet(&PAGE, mode);
    Ok(())
}

pub(super) fn proxy(mode: ListenAccess, g: &Globals) -> anyhow::Result<()> {
    g.allow("access proxy", &[])?;
    match route(g)? {
        Route::File(path) => offline(&path, &PROXY, mode),
        Route::Live(node) => proxy_live(&node, mode),
    }?;
    warn_localnet(&PROXY, mode);
    Ok(())
}

/// The warning after the result line; none for `localhost`.
fn localnet_warning(field: &Field, mode: ListenAccess) -> Option<String> {
    (mode == ListenAccess::Localnet).then(|| {
        format!(
            "{} To allow only this computer, run: {} access {} localhost.",
            field.risk,
            program_name(),
            field.label
        )
    })
}

fn warn_localnet(field: &Field, mode: ListenAccess) {
    if let Some(text) = localnet_warning(field, mode) {
        eprintln!("{text}");
    }
}

fn offline(path: &std::path::Path, field: &Field, mode: ListenAccess) -> anyhow::Result<()> {
    edit_file(path, "access", |s| (field.set)(s, mode))?;
    eprintln!(
        "{} access: {} ({NET_NAME} is not running, so the setting applies when it starts).",
        field.label,
        mode.as_str()
    );
    Ok(())
}

/// Saves the access choice mark in the folder of the settings file. A failure does not fail the command.
fn mark_chosen_beside(path: &std::path::Path) {
    let dir = match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => std::path::Path::new("."),
    };
    if let Err(e) = crate::web_gui::access_mark::mark_access_chosen(dir) {
        eprintln!(
            "page access: the choice is not saved ({e}); {NET_NAME} keeps the warning at start."
        );
    }
}

/// A narrower mode takes effect at once. A wider one waits for a restart: the node runs with the mode it started in.
fn takes_effect_now(mode: ListenAccess, status: &Value) -> bool {
    mode == ListenAccess::Localhost || status["listening"] == mode.as_str()
}

/// The page listens on the new address at once only when the status already says so.
fn page_live(node: &Node, mode: ListenAccess) -> anyhow::Result<()> {
    node.put_config(&patch(&PAGE, mode))?;
    let status = node.call("GET", "/api/auth/status", None)?;
    let name = mode.as_str();
    match takes_effect_now(mode, &status) {
        true => eprintln!("page access: {name} (takes effect immediately)."),
        false => eprintln!("page access: {name} (saved; takes effect after {NET_NAME} restarts)."),
    }
    Ok(())
}

/// The proxy restarts itself when the stored value differs from the one it runs with.
fn proxy_live(node: &Node, mode: ListenAccess) -> anyhow::Result<()> {
    let name = mode.as_str();
    let reply = node.put_config(&patch(&PROXY, mode))?;
    if proxy_off(&reply) {
        eprintln!("proxy access: {name} (saved; {PROXY_OFF_NOTE}).");
        return Ok(());
    }
    if !proxy_restart_needed(&reply) {
        refuse_while_restarting(node)?;
        eprintln!("proxy access: {name} (unchanged).");
        return Ok(());
    }
    if let Err(e) = node.call("POST", &node.net_path("actions/restart"), None) {
        return Err(restart_refused(&e));
    }
    eprintln!("{}", proxy_restart_text(name));
    Ok(())
}

/// The proxy restarts for a changed access, or for a listener that is switched off and still waits to come up.
/// The port alone does not count: this command does not change it.
fn proxy_restart_needed(reply: &Value) -> bool {
    restart_needed(reply, &[PROXY.path, "socks.enabled"])
}

/// The error for a refused restart request. A node that is already restarting answers "starting": the command
/// can simply be run again, restarting by hand is no help.
fn restart_refused(e: &anyhow::Error) -> anyhow::Error {
    let why = match e.downcast_ref::<ApiError>() {
        Some(refused) if !refused.message.is_empty() => refused.message.clone(),
        _ => e.to_string(),
    };
    let why = why.trim_end_matches('.');
    if why == format!("{NET_NAME} is starting") {
        return run_again();
    }
    anyhow::anyhow!(
        "Mesh Town saved the setting but could not restart the proxy: {why}. To use the setting, restart {NET_NAME}."
    )
}

/// The restart is asked for, not finished: the node answers before the proxy comes back.
fn proxy_restart_text(name: &str) -> String {
    format!("proxy access: {name} (proxy restarting).")
}

#[cfg(test)]
#[path = "mode_tests.rs"]
mod tests;
