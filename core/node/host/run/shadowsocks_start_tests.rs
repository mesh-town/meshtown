use super::*;
use crate::config::config_file::{self, CliOverrides, ConfigSource};

fn config_with(enabled: bool, port: u16) -> RunConfig {
    let mut run =
        config_file::prepare(&ConfigSource::Disabled, &CliOverrides::default(), false, 0).unwrap();
    let dir = std::env::temp_dir();
    run.file_report.path = Some(dir.join("meshtown-ss-start-test.json"));
    run.effective_settings.process.shadowsocks_enabled = enabled;
    run.effective_settings.process.shadowsocks_port = port;
    run
}

fn free_port() -> u16 {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.local_addr().unwrap().port()
}

#[tokio::test]
async fn disabled_shadowsocks_starts_nothing() {
    let port = free_port();
    assert!(start_shadowsocks(&config_with(false, port), None).is_none());
    let task = start_shadowsocks(&config_with(true, port), None).expect("the server starts");
    task.abort();
}
