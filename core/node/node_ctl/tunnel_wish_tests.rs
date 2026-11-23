//! `tunnel.enabled` reaches the tunnel actor from `apply_config` at once, with or without a node.

#![cfg(feature = "tunnel")]

use super::*;
use crate::members::network_key::NetworkKey;
use crate::node::node_ctl::tunnel_stub;
use crate::node::NodeConfig;
use crate::web_gui::NodeControl;

fn wish(on: bool) -> Settings {
    let mut s = Settings::default();
    s.process.tunnel_enabled = on;
    s
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn tunnel_wish_reaches_the_actor_without_a_node() {
    let stub = tunnel_stub();
    let _turn = stub.turn.lock().await;
    stub.wishes.lock().unwrap().clear();
    let ctl = NodeCtl::new_without_network(&Settings::default());
    ctl.apply_config(&wish(true), &["tunnel.enabled"]);
    assert_eq!(stub.wishes_after_wait(1).await, [true]);
    let st = ctl.ctl_shared.ctl_state.lock().unwrap();
    assert!(st.pending.is_empty(), "the wish is not kept for a node");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn live_tunnel_enabled_sends_wish() {
    let stub = tunnel_stub();
    let _turn = stub.turn.lock().await;
    stub.wishes.lock().unwrap().clear();
    let ctl = NodeCtl::new(&Settings::default());
    let key = NetworkKey::generate().unwrap();
    let node = crate::node::start_node(NodeConfig::for_loopback_test(key))
        .await
        .unwrap();
    ctl.attach(&node);
    ctl.apply_config(&wish(false), &["tunnel.enabled"]);
    assert_eq!(stub.wishes_after_wait(1).await, [false]);
    ctl.detach(crate::web_gui::NodeStatus::Stopping);
    node.shutdown().await;
}

/// One request that carries both fields: the wish is made with the new list already in place.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn put_with_apps_and_enabled_starts_with_new_list() {
    let stub = tunnel_stub();
    let _turn = stub.turn.lock().await;
    let handle = crate::node::node_ctl::tunnel_handle().expect("the stub is installed");
    let ctl = NodeCtl::new_without_network(&Settings::default());
    let mut settings = Settings::default();
    settings.process.tunnel_apps = vec!["old.exe".to_string()];
    ctl.apply_config(&settings, &["tunnel.apps"]);
    handle.clear_wish_snapshots();
    settings.process.tunnel_enabled = true;
    settings.process.tunnel_apps = vec!["a.exe".to_string()];
    ctl.apply_config(&settings, &["tunnel.enabled", "tunnel.apps"]);
    assert_eq!(handle.wish_snapshots(), [vec!["a.exe".to_string()]]);
}
