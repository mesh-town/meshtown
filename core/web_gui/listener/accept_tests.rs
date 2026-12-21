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
