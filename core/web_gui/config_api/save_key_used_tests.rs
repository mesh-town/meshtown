//! The used site names are cleared at a network switch, also when the owner keeps the published ports,
//! and at leaving the network: the names of the old network mean nothing in another one.

use std::path::{Path, PathBuf};

use crate::config::config_file::{
    self, CliOverrides, ConfigSource, LoadedConfigFile, PathRule, Settings,
};
use crate::ports_sharing::sites::UsedSite;
use crate::transport::net::NodeSecret;

use super::ConfigState;

fn temp_dir() -> PathBuf {
    static COUNTER: portable_atomic::AtomicU64 = portable_atomic::AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("mesh-save-used-{}-{}", std::process::id(), n));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn fresh_key(label: &str) -> String {
    crate::members::network_key::test_net(label).text
}

fn names() -> Vec<UsedSite> {
    vec![UsedSite {
        name: "wiki.corp.example".into(),
        node: NodeSecret::from_bytes(&[5u8; 32]).peer_id(),
    }]
}

/// A state with a file: key A and one used name.
fn state_with_name(dir: &Path, key_a: &str) -> ConfigState {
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
    s.net.ports_used_sites = names();
    let rev =
        config_file::save_config_file(&path, Some(state.file_report.rev), 1, &state.secret, &s)
            .unwrap();
    state.file_settings = s;
    state.file_report.rev = rev;
    state.current_network_key = Some(key_a.to_string());
    assert_eq!(file_settings(dir).net.ports_used_sites, names());
    state
}

fn file_settings(dir: &Path) -> Settings {
    match config_file::load_config_file(&dir.join("config.json")) {
        LoadedConfigFile::Parsed(p) => p.settings,
        _ => panic!("the settings file can't be read"),
    }
}

#[test]
fn network_switch_clears_used_sites() {
    let dir = temp_dir();
    let mut state = state_with_name(&dir, &fresh_key("a"));
    assert!(state.save_network_key(&fresh_key("b"), false).is_ok());
    assert!(state.file_settings.net.ports_used_sites.is_empty());
    assert!(file_settings(&dir).net.ports_used_sites.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn key_change_clears_used_sites_even_with_keep_ports() {
    let dir = temp_dir();
    let mut state = state_with_name(&dir, &fresh_key("a"));
    assert!(state.save_network_key(&fresh_key("b"), true).is_ok());
    assert!(state.file_settings.net.ports_used_sites.is_empty());
    assert!(file_settings(&dir).net.ports_used_sites.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn drop_network_clears_used_sites() {
    let dir = temp_dir();
    let mut state = state_with_name(&dir, &fresh_key("a"));
    let secret = NodeSecret::from_bytes(&[9u8; 32]);
    assert!(state.drop_network(secret, 2, false).is_ok());
    assert!(state.file_settings.net.ports_used_sites.is_empty());
    assert!(file_settings(&dir).net.ports_used_sites.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}
