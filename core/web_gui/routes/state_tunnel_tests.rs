//! The tunnel in the page: the `tunnel` block of the state and the repair route.

use serde_json::json;

#[cfg(feature = "tunnel")]
use crate::node::node_ctl::TunnelStatus;

#[cfg(feature = "tunnel")]
#[test]
fn state_has_tunnel_block() {
    let on = TunnelStatus::On {
        iface: "en0".into(),
    };
    let mut value = json!({"node": {}});
    super::tunnel::apply_status(&mut value, Some((&on, true)));
    assert_eq!(
        value["tunnel"],
        json!({"enabled": true, "status": "on", "iface": "en0", "error": null, "hold_error": null})
    );
    let bad = TunnelStatus::Error("refused".into());
    super::tunnel::apply_status(&mut value, Some((&bad, false)));
    assert_eq!(
        value["tunnel"],
        json!({"enabled": false, "status": "error", "iface": null, "error": "refused", "hold_error": null})
    );
    let needs = TunnelStatus::NeedsRepair;
    assert_eq!(needs.block(true)["status"], "needs_repair");
    // No control started in this process: no block.
    let mut bare = json!({"node": {}});
    super::tunnel::apply_status(&mut bare, None);
    assert!(bare.get("tunnel").is_none());
}

#[cfg(not(feature = "tunnel"))]
#[test]
fn state_has_no_tunnel_block_without_feature() {
    let mut value = json!({"node": {}});
    super::tunnel::apply_tunnel(&mut value);
    assert!(value.get("tunnel").is_none());
}

#[cfg(feature = "tunnel")]
mod repair {
    use std::sync::atomic::Ordering;

    use axum::http::{Method, StatusCode};

    use crate::node::node_ctl::tunnel_stub;
    use crate::web_gui::test_host::{
        config_with_key, send, slot_handle, test_app, FakeHost, SnapNode,
    };

    #[tokio::test]
    async fn repair_route_calls_restore() {
        let stub = tunnel_stub();
        let _turn = stub.turn.lock().await;
        stub.refuse_repair.store(false, Ordering::SeqCst);
        let before = stub.repairs.load(Ordering::SeqCst);
        let router = test_app(FakeHost::new(vec![])).0;
        let (status, body) = send(&router, Method::POST, "/api/tunnel/repair", "").await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(stub.repairs.load(Ordering::SeqCst), before + 1);
    }

    #[tokio::test]
    async fn repair_route_failure_is_conflict() {
        let stub = tunnel_stub();
        let _turn = stub.turn.lock().await;
        stub.refuse_repair.store(true, Ordering::SeqCst);
        let router = test_app(FakeHost::new(vec![])).0;
        let (status, body) = send(&router, Method::POST, "/api/tunnel/repair", "").await;
        stub.refuse_repair.store(false, Ordering::SeqCst);
        assert_eq!(status, StatusCode::CONFLICT, "{body}");
        assert_eq!(body["error"], "repair_failed", "{body}");
        assert!(body.to_string().contains("refused"), "{body}");
    }

    #[tokio::test]
    async fn state_route_has_tunnel_block() {
        let _stub = tunnel_stub();
        let main = slot_handle(
            "main",
            SnapNode::new(Default::default()),
            config_with_key(None),
        );
        let router = test_app(FakeHost::new(vec![main])).0;
        let (status, body) = send(&router, Method::GET, "/api/state", "").await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["tunnel"]["status"], "needs_repair", "{body}");
    }
}
