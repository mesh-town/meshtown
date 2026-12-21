//! Tests for `accept.rs`: the signals that wake the address check.

use std::time::Duration;

use crate::config::config_file::{IfaceFilter, ListenAccess};
use crate::web_gui::auth::state::AuthState;
use crate::web_gui::WebShared;

fn shared() -> WebShared {
    let auth = AuthState::new("c".to_string(), None, ListenAccess::Localhost);
    WebShared::new(0, String::new(), auth)
}

async fn woken(shared: &WebShared) -> bool {
    tokio::time::timeout(Duration::from_secs(1), shared.rebind.notified())
        .await
        .is_ok()
}

#[tokio::test]
async fn set_access_wakes_rebind() {
    let shared = shared();
    shared.set_access(ListenAccess::Localnet);
    assert!(woken(&shared).await);
}

#[tokio::test]
async fn set_ifaces_wakes_rebind() {
    let shared = shared();
    shared.set_ifaces(IfaceFilter::Any);
    assert!(woken(&shared).await);
}

#[tokio::test]
async fn rebind_signal_applies_before_tick() {
    use super::super::binds::bind_first;
    let loopback = std::net::Ipv4Addr::LOCALHOST;
    let (mut set, port) = bind_first(loopback, 0).await.unwrap();
    set.apply(&[]).await;
    let auth = AuthState::new("c".to_string(), None, ListenAccess::Localhost);
    let shared = std::sync::Arc::new(WebShared::new(port, String::new(), auth));
    let (stop_tx, stop_rx) = tokio::sync::watch::channel(false);
    let task = crate::node::output::spawn(super::accept_loop(
        set,
        axum::Router::new(),
        shared.clone(),
        stop_rx,
        Duration::from_secs(1),
    ));
    shared.set_access(ListenAccess::Localhost);
    let connect = async {
        while tokio::net::TcpStream::connect((loopback, port))
            .await
            .is_err()
        {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    let accepted = tokio::time::timeout(Duration::from_secs(1), connect).await;
    stop_tx.send(true).unwrap();
    task.await.unwrap();
    assert!(accepted.is_ok(), "the port stayed closed until the tick");
}
