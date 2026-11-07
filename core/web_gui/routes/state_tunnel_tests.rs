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
    super::tunnel::apply_status(&mut value, Some(&on));
    assert_eq!(
        value["tunnel"],
        json!({"state": "on", "iface": "en0", "error": null})
    );
    let bad = TunnelStatus::Error("refused".into());
    super::tunnel::apply_status(&mut value, Some(&bad));
    assert_eq!(
        value["tunnel"],
        json!({"state": "error", "iface": null, "error": "refused"})
    );
    let needs = TunnelStatus::NeedsRepair;
    assert_eq!(needs.block()["state"], "needs_repair");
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
    use std::sync::OnceLock;

    use axum::http::{Method, StatusCode};
    use tokio::sync::{mpsc, watch};

    use crate::node::node_ctl::{TunnelHandle, TunnelStatus};
    use crate::web_gui::test_host::{send, test_app, FakeHost};

    /// How many repairs the stub actor has taken. The handle is the process's one, so the stub lives
    /// on a thread of its own for all tests.
    static REPAIRS: OnceLock<std::sync::atomic::AtomicUsize> = OnceLock::new();

    fn install_stub() {
        let (tx, mut rx) = mpsc::unbounded_channel();
        let (_status, status_rx) = watch::channel(TunnelStatus::NeedsRepair);
        REPAIRS.get_or_init(Default::default);
        if !crate::node::node_ctl::install_handle(TunnelHandle::new(tx, status_rx)) {
            return;
        }
        std::thread::spawn(move || {
            let _keep = _status;
            while let Some(cmd) = rx.blocking_recv() {
                if let crate::node::node_ctl::TunnelCmd::Repair(reply) = cmd {
                    REPAIRS
                        .get()
                        .unwrap()
                        .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    let _ = reply.send(Ok(()));
                }
            }
        });
    }

    #[tokio::test]
    async fn repair_route_calls_restore() {
        install_stub();
        let router = test_app(FakeHost::new(vec![])).0;
        let (status, body) = send(&router, Method::POST, "/api/tunnel/repair", "").await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert!(
            REPAIRS
                .get()
                .unwrap()
                .load(std::sync::atomic::Ordering::SeqCst)
                >= 1
        );
    }
}
