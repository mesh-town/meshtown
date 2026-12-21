//! Integration test of the page listener addresses: with `web.access = localnet` the page listens on
//! `127.0.0.1` and the addresses of local networks, never on every address.
//! Linux only: other systems send `127.0.0.2` to the loopback interface too.
#![cfg(target_os = "linux")]

#[path = "common/web_listener.rs"]
mod common;

use meshtown_core::config::config_file::ListenAccess;
use std::net::TcpStream;

#[tokio::test(flavor = "multi_thread")]
async fn localnet_refuses_other_loopback() {
    let dir = common::scratch("binds");
    let mut run = common::run_config(&dir);
    run.effective_settings.process.web_access = ListenAccess::Localnet;
    run.file_settings.process.web_access = ListenAccess::Localnet;
    let (handle, _node) = common::start_web(&dir, &run).await;
    let port = handle.shared.port();

    assert!(TcpStream::connect(("127.0.0.1", port)).is_ok());
    assert!(TcpStream::connect(("127.0.0.2", port)).is_err());

    handle.shutdown(std::time::Duration::from_secs(3)).await;
    common::cleanup(&dir);
}
