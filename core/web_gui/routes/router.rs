//! The routes of the node page by group. `table.rs` holds the table and adds the shared `fallback`
//! (404) and the layer of headers and guards.

use std::sync::Arc;

use axum::routing::{get, post, put};
use axum::Router;

use super::table::RouteTable;
use super::{
    actions, apps, auth, auth_password, browser_probe, config, domains, exit_internal_check, idle,
    inspect, invites, join_target, latest_release, log, nets, network, overview, pages, peers,
    shadowsocks, state, state_host, support_report, token_rotate, tunnel,
};
use crate::web_gui::App;

use super::helpers::bad_method;

/// Builds the router of the node page from the route table.
pub(crate) fn router(app: Arc<App>) -> Router {
    route_table().into_router(app)
}

/// All routes of the page, by group.
pub(super) fn route_table() -> RouteTable {
    let table = RouteTable::new();
    let table = register_pages(table);
    let table = register_net_routes(table, "/api");
    let table = register_net_routes(table, "/api/net/{slot}");
    let table = register_process(table);
    let table = register_auth(table);
    let table = register_token(table);
    let table = shadowsocks::register_shadowsocks(table);
    register_host(table)
}

fn register_pages(router: RouteTable) -> RouteTable {
    pages::register(router)
}

/// Registers the routes of one network under `base`: `/api` addresses the primary slot, `/api/net/{slot}`
/// any slot. Most handlers serve both (`SlotParam` reads the prefix); `join` differs, see `register_network`.
pub(crate) fn register_net_routes(router: RouteTable, base: &str) -> RouteTable {
    let router = router.route(
        &format!("{base}/state"),
        get(state::state_handler).fallback(bad_method),
    );
    let router = register_config(router, base);
    let router = register_peers(router, base);
    let router = register_domains(router, base);
    let router = register_actions(router, base);
    let router = register_network(router, base);
    let router = invites::register_invites(router, base);
    crate::web_gui::members::register_members(router, base)
}

/// The list of networks and the overview of all of them: process routes with their own paths.
fn register_host(router: RouteTable) -> RouteTable {
    router
        .route(
            "/api/nets",
            get(nets::nets_get_handler)
                .post(nets::nets_post_handler)
                .fallback(bad_method),
        )
        .route(
            "/api/overview",
            get(overview::overview_handler).fallback(bad_method),
        )
        .route(
            "/api/notices/ack",
            post(state_host::notices_ack_handler).fallback(bad_method),
        )
}

/// Routes of the process: registered once, without a slot prefix.
fn register_process(router: RouteTable) -> RouteTable {
    router
        .route(
            "/api/apps/installed",
            get(apps::installed_handler).fallback(bad_method),
        )
        .route(
            "/api/browser-probe",
            get(browser_probe::probe_handler).fallback(bad_method),
        )
        .route(
            "/api/exit-internal/check",
            post(exit_internal_check::check_handler).fallback(bad_method),
        )
        .route("/api/idle", post(idle::idle_handler).fallback(bad_method))
        .route(
            "/api/latest-release",
            get(latest_release::latest_release_handler).fallback(bad_method),
        )
        .route("/api/log", get(log::log_handler).fallback(bad_method))
        .route(
            "/api/log/download",
            get(log::log_download_handler).fallback(bad_method),
        )
        .route(
            "/api/support-report",
            get(support_report::support_report_handler).fallback(bad_method),
        )
        .route(
            "/api/actions/stop",
            post(actions::action_stop_handler).fallback(bad_method),
        )
        .route(
            "/api/tunnel/repair",
            post(tunnel::repair_handler).fallback(bad_method),
        )
}

fn register_config(router: RouteTable, base: &str) -> RouteTable {
    router.route(
        &format!("{base}/config"),
        get(config::config_get_handler)
            .put(config::config_put_handler)
            .fallback(bad_method),
    )
}

fn register_peers(router: RouteTable, base: &str) -> RouteTable {
    router
        .route(
            &format!("{base}/peer-addresses"),
            get(peers::peer_addresses_get_handler)
                .post(peers::peer_addresses_post_handler)
                .fallback(bad_method),
        )
        .route(
            &format!("{base}/network/key"),
            get(peers::network_key_handler).fallback(bad_method),
        )
        .route(
            &format!("{base}/network/invite-name"),
            get(peers::invite_name_handler).fallback(bad_method),
        )
        .route(
            &format!("{base}/network/invite"),
            post(peers::network_invite_handler).fallback(bad_method),
        )
}

fn register_domains(router: RouteTable, base: &str) -> RouteTable {
    router.route(
        &format!("{base}/domains"),
        post(domains::domains_post_handler)
            .delete(domains::domains_delete_handler)
            .fallback(bad_method),
    )
}

fn register_actions(router: RouteTable, base: &str) -> RouteTable {
    router
        .route(
            &format!("{base}/actions/find-exit"),
            post(actions::action_find_exit_handler).fallback(bad_method),
        )
        .route(
            &format!("{base}/actions/check-domain"),
            post(actions::action_check_domain_handler).fallback(bad_method),
        )
        .route(
            &format!("{base}/actions/check-all"),
            post(actions::action_check_all_handler).fallback(bad_method),
        )
        .route(
            &format!("{base}/actions/restart"),
            post(actions::action_restart_handler).fallback(bad_method),
        )
}

/// `/api/network/join` without a slot picks the slot for an invite itself; `/api/net/{slot}/network/join`
/// joins the slot it names.
fn register_network(router: RouteTable, base: &str) -> RouteTable {
    let join = match base == "/api" {
        true => post(join_target::network_join_auto_handler),
        false => post(network::network_join_handler),
    };
    router
        .route(&format!("{base}/network/join"), join.fallback(bad_method))
        .route(
            &format!("{base}/network/create"),
            post(network::network_create_handler).fallback(bad_method),
        )
        .route(
            &format!("{base}/network/inspect"),
            post(inspect::network_inspect_handler).fallback(bad_method),
        )
}

fn register_auth(router: RouteTable) -> RouteTable {
    router
        .route(
            "/api/auth/proof",
            get(auth::proof_handler).fallback(bad_method),
        )
        .route(
            "/api/auth/status",
            get(auth::status_handler).fallback(bad_method),
        )
        .route(
            "/api/auth/token",
            post(auth::token_handler).fallback(bad_method),
        )
        .route(
            "/api/auth/login",
            post(auth::login_handler).fallback(bad_method),
        )
        .route(
            "/api/auth/logout",
            post(auth::logout_handler).fallback(bad_method),
        )
        .route(
            "/api/auth/reset",
            post(auth::reset_handler).fallback(bad_method),
        )
        .route(
            "/api/auth/link",
            post(auth::link_handler).fallback(bad_method),
        )
        .route(
            "/api/auth/password",
            put(auth_password::password_put_handler).fallback(bad_method),
        )
}

fn register_token(router: RouteTable) -> RouteTable {
    router.route(
        "/api/token/rotate",
        post(token_rotate::token_rotate_handler).fallback(bad_method),
    )
}

#[cfg(test)]
#[path = "router_tests.rs"]
mod tests;
