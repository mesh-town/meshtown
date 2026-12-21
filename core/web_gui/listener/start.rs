//! Starts the page listener: `start_web_page`, token handling and the announce line.

use std::sync::Arc;

use super::super::auth::access::bind_ip;
use super::super::auth::state::AuthState;
use super::super::auth::tickets::temp_ttl_text;
use super::super::{
    cookie, token, App, HostControl, WebHandle, WebOptions, WebShared, WebStartError,
};
use super::accept::accept_loop;
use super::binds::bind_first;
use crate::node::output::NET_NAME;

/// Starts the node page: binds the listener, prints the announce line and spawns the accept loop.
/// The token is never printed anywhere —
/// the log line at the final step doesn't contain it.
pub async fn start_web_page(
    opts: WebOptions,
    run_config: &crate::config::config_file::RunConfig,
    host: Arc<dyn HostControl>,
) -> Result<WebHandle, WebStartError> {
    if !opts.enabled {
        return Err(WebStartError::Disabled);
    }

    let stored = stored_token_before_bind(&opts)?;

    let ip = bind_ip(run_config.effective_settings.process.web_access);
    let (listeners, port) = bind_first(ip, opts.port).await?;

    let token = token_after_bind(&opts, stored);

    let (app, router) = build_web_app(&opts, run_config, host, port, token);

    let shared = app.shared.clone();
    let (stop_tx, stop_rx) = tokio::sync::watch::channel(false);

    announce_start(&shared);

    let task = crate::node::output::spawn(accept_loop(
        listeners,
        router,
        shared.clone(),
        stop_rx,
        opts.drain,
    ));

    Ok(WebHandle {
        shared,
        stop: stop_tx,
        task,
    })
}

/// The node's own token is on disk before the port opens: a second start with the same settings, seeing
/// the busy port, must already find the token to recognise the running node. A fixed token waits for the bind.
fn stored_token_before_bind(opts: &WebOptions) -> Result<Option<String>, WebStartError> {
    if opts.fixed_token.is_some() {
        return Ok(None);
    }
    match token::resolve_stored_token(opts.token_dir.as_deref()) {
        Ok(token) => Ok(Some(token)),
        Err(reason) => {
            let err = WebStartError::Random(reason);
            crate::node::output::say("web", err.to_string());
            Err(err)
        }
    }
}

/// The token for the running page: the one resolved before the bind, or the fixed one saved now that the
/// port is ours (a failed second start must not overwrite the token of the running node).
fn token_after_bind(opts: &WebOptions, stored: Option<String>) -> String {
    let fixed = opts
        .fixed_token
        .clone()
        .map(|t| token::persist_fixed_token(opts.token_dir.as_deref(), t));
    stored.or(fixed).unwrap_or_default()
}

/// Builds the shared state, the app and the router for the page listening on `port`.
fn build_web_app(
    opts: &WebOptions,
    run_config: &crate::config::config_file::RunConfig,
    host: Arc<dyn HostControl>,
    port: u16,
    token: String,
) -> (Arc<App>, axum::Router) {
    let auth = AuthState::new(
        cookie::session_cookie_name(&run_config.secret.peer_id()),
        opts.token_dir.clone(),
        run_config.effective_settings.process.web_access,
    );
    auth.set_ifaces(run_config.effective_settings.process.web_ifaces.clone());
    let shared = Arc::new(WebShared::new(port, token, auth));
    let app = Arc::new(App {
        shared,
        host,
        token_dir: opts.token_dir.clone(),
        stopping: std::sync::atomic::AtomicBool::new(false),
        pending_invites: Default::default(),
    });
    let router = super::super::routes::router(app.clone());
    (app, router)
}

/// The log line about the page being up: sign-in addresses. The permanent token doesn't get into it.
fn announce_start(shared: &WebShared) {
    let urls = shared.issue_entry_urls();
    let text = announce_text(&urls, shared.auth.password_set());
    crate::node::output::say("web", text);
}

/// The announce text: no password — a link with a one-time token, with a password — sign-in by password.
fn announce_text(urls: &[String], password_set: bool) -> String {
    let addrs = urls.join(" or ");
    if password_set {
        return format!("{NET_NAME} page: {addrs} — password sign-in");
    }
    format!(
        "{NET_NAME} page: {addrs} — sign-in link, valid for {}, single use",
        temp_ttl_text()
    )
}

#[cfg(test)]
#[path = "start_tests.rs"]
mod tests;
