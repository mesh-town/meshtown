//! Devices are cleared where published ports are: a network switch without keeping ports, and leaving the network.

use std::net::SocketAddrV4;
use std::path::{Path, PathBuf};

use crate::config::config_file::{
    self, CliOverrides, ConfigSource, LoadedConfigFile, PathRule, Settings,
};
use crate::ports_sharing::{Audience, Proto, SharedDevice};
use crate::transport::net::NodeSecret;

use super::ConfigState;

fn temp_dir() -> PathBuf {
    static COUNTER: portable_atomic::AtomicU64 = portable_atomic::AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("mesh-save-dev-{}-{}", std::process::id(), n));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn fresh_key(label: &str) -> String {
    crate::members::network_key::test_net(label).text
}

fn devices() -> Vec<SharedDevice> {
    vec![SharedDevice {
        port: 8080,
        proto: Proto::Tcp,
        name: "camera".into(),
        audience: Audience::All,
        address: "192.168.1.50:80".parse::<SocketAddrV4>().unwrap(),
    }]
}

/// A state with a file: key A and one device, no published ports.
fn state_with_device(dir: &Path, key_a: &str) -> ConfigState {
    let path = dir.join("config.json");
    let source = ConfigSource::File {
        path: path.clone(),
        may_create: true,
        rule: PathRule::Explicit,
    };
    let run = config_file::prepare(&source, &CliOverrides::default(), true, 0).unwrap();
    let mut state = ConfigState::from_run(&run);
    let mut s = state.file_settings.clone();
    s.net.network_key = Some(key_a.to_string());
    s.net.ports_devices = devices();
    let rev =
        config_file::save_config_file(&path, Some(state.file_report.rev), 1, &state.secret, &s)
            .unwrap();
    state.file_settings = s;
    state.file_report.rev = rev;
    state.current_network_key = Some(key_a.to_string());
    state
}

fn file_settings(dir: &Path) -> Settings {
    match config_file::load_config_file(&dir.join("config.json")) {
        LoadedConfigFile::Parsed(p) => p.settings,
        _ => panic!("the settings file can't be read"),
    }
}

#[test]
fn switch_without_keeping_ports_clears_devices() {
    let dir = temp_dir();
    let mut state = state_with_device(&dir, &fresh_key("a"));
    assert!(state.save_network_key(&fresh_key("b"), false).is_ok());
    assert!(state.file_settings.net.ports_devices.is_empty());
    assert!(file_settings(&dir).net.ports_devices.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn switch_keeping_ports_keeps_devices() {
    let dir = temp_dir();
    let mut state = state_with_device(&dir, &fresh_key("a"));
    assert!(state.save_network_key(&fresh_key("b"), true).is_ok());
    assert_eq!(state.file_settings.net.ports_devices, devices());
    assert_eq!(file_settings(&dir).net.ports_devices, devices());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn drop_network_clears_devices() {
    let dir = temp_dir();
    let mut state = state_with_device(&dir, &fresh_key("a"));
    let secret = NodeSecret::from_bytes(&[9u8; 32]);
    assert!(state.drop_network(secret, 2, false).is_ok());
    assert!(state.file_settings.net.ports_devices.is_empty());
    assert!(file_settings(&dir).net.ports_devices.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}
