//! What `apply` reports to the tunnel control.

use super::ProxyFront;
use crate::config::config_file::ProcessSettings;
use crate::node::node_ctl::tunnel_stub;

#[tokio::test]
async fn apply_tells_the_tunnel_control_the_proxy_state() {
    let stub = tunnel_stub();
    let _turn = stub.turn.lock().await;
    let off = ProcessSettings {
        socks_enabled: false,
        socks_port: 4711,
        ..ProcessSettings::default()
    };
    let front = ProxyFront::bind(&off).await.unwrap();
    let before = stub.proxies.lock().unwrap().len();
    front.apply(&off).await.unwrap();
    let seen = stub.proxies_after_wait(before + 1).await;
    assert!(seen[before..].contains(&(false, 4711)), "{seen:?}");
}
