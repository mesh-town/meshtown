//! Starts the page listener: `start_web_page`, token handling and the announce line.

use std::sync::Arc;

use super::super::access_mark::is_access_chosen;
use super::super::auth::access::IfaceAddr;
use super::super::auth::iface_nets::public_addrs;
use super::super::auth::iface_os::current_view;
use super::super::auth::state::AuthState;
use super::super::auth::tickets::temp_ttl_text;
use super::super::routes::report_parts;
use super::super::{
    cookie, token, App, HostControl, WebHandle, WebOptions, WebShared, WebStartError,
};
use super::accept::{accept_loop, print_events, wanted_addrs};
use super::binds::bind_first;
use crate::member_log::source::ReportSource;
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

    let (mut listeners, port) = bind_first(std::net::Ipv4Addr::LOCALHOST, opts.port).await?;

    let token = token_after_bind(&opts, stored);

    let (app, router) = build_web_app(&opts, run_config, host, port, token);

    let shared = app.shared.clone();
    let (stop_tx, stop_rx) = tokio::sync::watch::channel(false);

    let failed = listeners.apply(&wanted_addrs(&shared)).await;
    print_events(&failed, port, true);

    announce_start(&shared);
    say_open_warning(&shared, &listeners.open_addrs());
    say_public_addrs(port, !listeners.open_addrs().is_empty());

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
    offer_report(&app);
    let router = super::super::routes::router(app.clone());
    (app, router)
}

/// Gives the report of this page to the members that may read the log. A stopped page gives none.
fn offer_report(app: &Arc<App>) {
    let app = Arc::downgrade(app);
    ReportSource::process().set(Arc::new(move || {
        let app = app.upgrade();
        Box::pin(async move { Some(report_parts(&*app?, None).await?.parts) })
    }));
}

/// The log line about the page being up: sign-in addresses. The permanent token doesn't get into it.
fn announce_start(shared: &WebShared) {
    let urls = shared.issue_entry_urls();
    let text = announce_text(&urls, shared.auth.password_set());
    crate::node::output::say("web", text);
}

/// The two warning lines at start: the page is open to networks and the owner has not chosen yet.
fn say_open_warning(shared: &WebShared, open_ips: &[std::net::Ipv4Addr]) {
    let open: Vec<IfaceAddr> = shared
        .auth
        .page_addrs()
        .into_iter()
        .filter(|(_, ip)| open_ips.contains(ip))
        .collect();
    let chosen = is_access_chosen(shared.auth.password_dir.as_deref());
    for line in warn_lines(&open, chosen) {
        crate::node::output::say("web", line);
    }
}

/// The warning lines. None when the owner has chosen or no network address is open.
fn warn_lines(open: &[IfaceAddr], chosen: bool) -> Vec<String> {
    if chosen || open.is_empty() {
        return Vec::new();
    }
    let list: Vec<String> = open.iter().map(|(n, ip)| format!("{n} {ip}")).collect();
    vec![
        format!(
            "The Mesh Town page is open to devices in these networks: {}. The page does not encrypt the connection.",
            list.join(", ")
        ),
        "To allow only this computer, run: meshtown access page localhost. To keep these networks and stop this message, run: meshtown access page localnet.".to_string(),
    ]
}

/// The log line about public addresses, if the machine has any.
fn say_public_addrs(port: u16, lan_open: bool) {
    let public = public_addrs(&current_view());
    if let Some(line) = public_line(&public, lan_open, port) {
        crate::node::output::say("web", line);
    }
}

/// The page never opens on public addresses. Without a network address it also tells how to reach the page.
fn public_line(public: &[IfaceAddr], lan_open: bool, port: u16) -> Option<String> {
    if public.is_empty() {
        return None;
    }
    let list: Vec<String> = public.iter().map(|(n, ip)| format!("{n} {ip}")).collect();
    let mut line = format!(
        "The Mesh Town page does not open on public addresses: {}.",
        list.join(", ")
    );
    if !lan_open {
        line.push_str(&format!(" To open the page from another computer, run there: ssh -L {port}:127.0.0.1:{port} <this server>."));
    }
    Some(line)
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
