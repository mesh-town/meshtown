//! Route table of the node page: every network path answers under both prefixes, every process path once.

use axum::http::{Method, StatusCode};

use crate::web_gui::routes::pages::PAGES;
use crate::web_gui::test_host::send;
use crate::web_gui::test_host::{config_with_key, slot_handle, test_app, FakeHost, SnapNode};

const NET_PATHS: [&str; 20] = [
    "state",
    "config",
    "peer-addresses",
    "network/key",
    "network/invite",
    "network/join",
    "network/create",
    "domains",
    "actions/find-exit",
    "actions/check-domain",
    "actions/check-all",
    "actions/restart",
    "members",
    "members/exclude",
    "members/unexclude",
    "members/admit",
    "members/block",
    "members/unblock",
    "members/leave",
    "members/log",
];

const PROCESS_PATHS: [&str; 16] = [
    "/api/apps/installed",
    "/api/browser-probe",
    "/api/log",
    "/api/log/download",
    "/api/support-report",
    "/api/actions/stop",
    "/api/auth/status",
    "/api/auth/token",
    "/api/auth/login",
    "/api/auth/logout",
    "/api/auth/reset",
    "/api/auth/link",
    "/api/auth/password",
    "/api/token/rotate",
    "/api/nets",
    "/api/overview",
];

const OTHER: &str = "ab2c3d";

fn app_router() -> axum::Router {
    let main = slot_handle(
        "main",
        SnapNode::new(Default::default()),
        config_with_key(None),
    );
    let other = slot_handle(
        OTHER,
        SnapNode::new(Default::default()),
        config_with_key(None),
    );
    test_app(FakeHost::new(vec![main, other])).0
}

/// A method no route allows: an existing path answers 405 `bad_method`, a missing one 404.
async fn path_exists(router: &axum::Router, path: &str) -> bool {
    let (status, body) = send(router, Method::PATCH, path, "").await;
    status == StatusCode::METHOD_NOT_ALLOWED && body["error"] == "bad_method"
}

#[test]
fn thirteen_static_pages() {
    assert_eq!(PAGES.len(), 13, "static pages");
}

#[tokio::test]
async fn net_paths_answer_under_both_prefixes() {
    // given
    let router = app_router();
    let mut found = 0;
    // when
    for base in ["/api", &format!("/api/net/{OTHER}")] {
        for path in NET_PATHS {
            found += usize::from(path_exists(&router, &format!("{base}/{path}")).await);
        }
    }
    // then
    assert_eq!(
        found, 40,
        "network paths found under /api and /api/net/<slot>"
    );
}

#[tokio::test]
async fn process_paths_answer_once_and_not_under_a_slot() {
    // given
    let router = app_router();
    let mut found = 0;
    let mut prefixed = 0;
    // when
    for path in PROCESS_PATHS {
        found += usize::from(path_exists(&router, path).await);
        let slotted = path.replacen("/api/", &format!("/api/net/{OTHER}/"), 1);
        prefixed += usize::from(path_exists(&router, &slotted).await);
    }
    // then
    assert_eq!(found, 16, "process paths");
    assert_eq!(prefixed, 0, "process paths under a slot prefix");
}

#[test]
fn the_route_count_is_sixty_nine() {
    assert_eq!(
        PAGES.len() + 2 * NET_PATHS.len() + PROCESS_PATHS.len(),
        69,
        "pages, network paths twice, process paths"
    );
}
