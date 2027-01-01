//! Tests for the `<label>.meshtown` form of `Host` and `Origin` in `guard.rs`.

use super::tests::{check_request, code_of, conn, error_code, get, lo, parts, shared, PORT};
use super::*;
use std::sync::Arc;

use crate::web_gui::test_host::{
    config_with_key, slot_handle, test_app, FakeHost, SnapNode, PORT as TEST_PORT,
};
use http_body_util::BodyExt;
use tower::ServiceExt;

const NAME: &str = "node-1.meshtown";

fn named() -> String {
    format!("{NAME}:{PORT}")
}

#[test]
fn loopback_client_may_use_mesh_name_with_port() {
    let p = get("/api/auth/status", &[("host", &named())]);
    assert!(check_request(&p, &lo(), &shared(ListenAccess::Localhost)).is_ok());
}

#[test]
fn loopback_client_may_use_mesh_name_without_port() {
    let p = get("/api/auth/status", &[("host", NAME)]);
    assert!(check_request(&p, &lo(), &shared(ListenAccess::Localhost)).is_ok());
}

#[test]
fn mesh_name_is_case_insensitive() {
    let p = get("/api/auth/status", &[("host", "Node-1.MeshTown")]);
    assert!(check_request(&p, &lo(), &shared(ListenAccess::Localhost)).is_ok());
}

#[tokio::test]
async fn foreign_names_are_bad_host_even_from_loopback() {
    for host in [
        "localhost",
        "x.meshtown.evil",
        "a.b.meshtown",
        "node.meshtown:0",
        "node.meshtown:70000",
    ] {
        let p = get("/api/auth/status", &[("host", host)]);
        let err = check_request(&p, &lo(), &shared(ListenAccess::Localhost)).unwrap_err();
        assert_eq!(code_of(&err), StatusCode::FORBIDDEN, "{host}");
        assert_eq!(error_code(err).await, "bad_host", "{host}");
    }
}

#[tokio::test]
async fn own_name_with_a_bad_port_is_bad_host() {
    for host in [
        "node-1.meshtown:0",
        "node-1.meshtown:70000",
        "node-1.meshtown:",
        "node-1.meshtown:80:80",
    ] {
        let p = get("/api/auth/status", &[("host", host)]);
        let err = check_request(&p, &lo(), &shared(ListenAccess::Localhost)).unwrap_err();
        assert_eq!(code_of(&err), StatusCode::FORBIDDEN, "{host}");
        assert_eq!(error_code(err).await, "bad_host", "{host}");
    }
}

#[tokio::test]
async fn non_loopback_client_gets_bad_host_for_mesh_name() {
    let c = conn("192.168.1.5:50000", &format!("192.168.1.9:{PORT}"));
    let p = get("/api/auth/status", &[("host", &named())]);
    let err = check_request(&p, &c, &shared(ListenAccess::Localnet)).unwrap_err();
    assert_eq!(error_code(err).await, "bad_host");
}

#[tokio::test]
async fn second_host_value_with_mesh_name_is_bad_host() {
    let p = get(
        "/api/auth/status",
        &[("host", &named()), ("host", &named())],
    );
    let err = check_request(&p, &lo(), &shared(ListenAccess::Localhost)).unwrap_err();
    assert_eq!(error_code(err).await, "bad_host");
}

#[test]
fn origin_with_the_accepted_name_passes() {
    let origin = format!("http://{}", named());
    let p = parts(
        "POST",
        "/api/auth/login",
        &[("host", &named()), ("origin", &origin)],
    );
    assert!(check_request(&p, &lo(), &shared(ListenAccess::Localhost)).is_ok());
}

#[tokio::test]
async fn origin_literal_does_not_match_mesh_name_host() {
    let origin = format!("http://127.0.0.1:{PORT}");
    let p = parts(
        "POST",
        "/api/auth/login",
        &[("host", &named()), ("origin", &origin)],
    );
    let err = check_request(&p, &lo(), &shared(ListenAccess::Localhost)).unwrap_err();
    assert_eq!(error_code(err).await, "bad_origin");
}

#[tokio::test]
async fn post_without_origin_on_mesh_name_is_bad_origin() {
    let p = parts("POST", "/api/auth/login", &[("host", &named())]);
    let err = check_request(&p, &lo(), &shared(ListenAccess::Localhost)).unwrap_err();
    assert_eq!(error_code(err).await, "bad_origin");
}

#[tokio::test]
async fn absolute_form_with_mesh_name_is_bad_host() {
    let uri = format!("http://{}/api/auth/status", named());
    let p = get(&uri, &[("host", &named())]);
    let err = check_request(&p, &lo(), &shared(ListenAccess::Localhost)).unwrap_err();
    assert_eq!(error_code(err).await, "bad_host");
}

/// `GET /api/auth/status` from loopback with `host` in `Host`, through the router.
async fn status_of(router: &axum::Router, host: &str) -> (StatusCode, serde_json::Value) {
    let req = axum::http::Request::builder()
        .uri("/api/auth/status")
        .header("host", host)
        .extension(ConnInfo::loopback(TEST_PORT))
        .body(axum::body::Body::empty())
        .unwrap();
    let resp = router.clone().oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let body = serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null);
    (status, body)
}

/// Start of the id of the node under test, then the rest of the 64 hex digits.
const ID: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const OTHER_ID: &str = "fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210";

/// The router over one town per name; `None` — the node of that town does not run.
fn towns(names: &[Option<(&str, &str)>]) -> (axum::Router, Vec<Arc<SnapNode>>) {
    let slots = ["main", "ab2c3d", "ab2c3e", "ab2c3f"];
    let mut nodes = Vec::new();
    let mut handles = Vec::new();
    for (slot, own) in slots.iter().zip(names) {
        let node = SnapNode::new(Default::default());
        if let Some((name, id)) = own {
            node.set_own_name(name, id);
        }
        nodes.push(node.clone());
        handles.push(slot_handle(slot, node, config_with_key(None)));
    }
    (test_app(FakeHost::new(handles)).0, nodes)
}

async fn assert_opens(router: &axum::Router, host: &str) {
    let (status, body) = status_of(router, host).await;
    assert_eq!(status, StatusCode::OK, "{host}: {body}");
}

async fn assert_bad_host(router: &axum::Router, host: &str) {
    let (status, body) = status_of(router, host).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{host}: {body}");
    assert_eq!(body["error"], "bad_host", "{host}");
}

#[tokio::test]
async fn a_name_of_another_node_is_bad_host() {
    let (router, _) = towns(&[Some(("my-node", ID))]);
    assert_bad_host(&router, "other.meshtown").await;
}

#[tokio::test]
async fn every_town_name_opens_the_page() {
    let (router, _) = towns(&[
        Some(("Café Router", ID)),
        None,
        Some(("attic", ID)),
        Some(("!!!", ID)),
    ]);
    assert_opens(&router, "cafe-router.meshtown").await;
    assert_opens(&router, &format!("ATTIC.meshtown:{TEST_PORT}")).await;
    assert_opens(&router, "node.meshtown").await;
}

#[tokio::test]
async fn name_with_the_start_of_the_id_opens_the_page() {
    let (router, _) = towns(&[Some(("attic", ID)), Some(("shed", OTHER_ID))]);
    for start in [&ID[..4], &ID[..12]] {
        assert_opens(&router, &format!("attic-{start}.meshtown")).await;
    }
    for tail in [&ID[..3], "9999", &ID[4..8], &OTHER_ID[..4]] {
        assert_bad_host(&router, &format!("attic-{tail}.meshtown")).await;
    }
}

#[tokio::test]
async fn a_new_name_works_at_once() {
    let (router, nodes) = towns(&[Some(("attic", ID))]);
    assert_opens(&router, "attic.meshtown").await;
    nodes[0].set_own_name("loft", ID);
    assert_opens(&router, "loft.meshtown").await;
    assert_bad_host(&router, "attic.meshtown").await;
}

#[test]
fn names_are_read_only_for_a_mesh_name_from_loopback() {
    let calls = std::cell::Cell::new(0);
    let names = || {
        calls.set(calls.get() + 1);
        Vec::new()
    };
    let shared = shared(ListenAccess::Localnet);
    let literal = format!("127.0.0.1:{PORT}");
    let p = get("/api/auth/status", &[("host", &literal)]);
    assert!(super::check_request(&p, &lo(), &shared, names).is_ok());
    let c = conn("192.168.1.5:50000", &format!("192.168.1.9:{PORT}"));
    let p = get("/api/auth/status", &[("host", NAME)]);
    assert!(super::check_request(&p, &c, &shared, names).is_err());
    assert_eq!(calls.get(), 0);
}
