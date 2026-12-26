//! A new town and leaving a town close the log: the members of another town are other people.

use std::path::{Path, PathBuf};

use crate::config::config_file::{
    self, CliOverrides, ConfigSource, LoadedConfigFile, PathRule, Settings,
};
use crate::ports_sharing::types::Audience;
use crate::transport::net::NodeSecret;

use super::ConfigState;

fn temp_dir() -> PathBuf {
    static COUNTER: portable_atomic::AtomicU64 = portable_atomic::AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("mesh-save-log-{}-{}", std::process::id(), n));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn fresh_key(label: &str) -> String {
    crate::members::network_key::test_net(label).text
}

fn everyone() -> Option<Audience> {
    Some(Audience::All)
}

/// A state with a file: key A and a log open to every member.
fn state_with_open_log(dir: &Path, key_a: &str) -> ConfigState {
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
    s.net.log_readers = everyone();
    let rev =
        config_file::save_config_file(&path, Some(state.file_report.rev), 1, &state.secret, &s)
            .unwrap();
    state.file_settings = s;
    state.file_report.rev = rev;
    state.current_network_key = Some(key_a.to_string());
    assert_eq!(file_settings(dir).net.log_readers, everyone());
    state
}

fn file_settings(dir: &Path) -> Settings {
    match config_file::load_config_file(&dir.join("config.json")) {
        LoadedConfigFile::Parsed(p) => p.settings,
        _ => panic!("the settings file can't be read"),
    }
}

fn assert_closed(dir: &Path, state: &ConfigState) {
    assert_eq!(state.file_settings.net.log_readers, None);
    assert_eq!(file_settings(dir).net.log_readers, None);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_new_town_closes_the_log() {
    for keep_ports in [false, true] {
        let dir = temp_dir();
        let mut state = state_with_open_log(&dir, &fresh_key("a"));
        assert!(state.save_network_key(&fresh_key("b"), keep_ports).is_ok());
        assert_closed(&dir, &state);
    }
}

#[test]
fn dropping_the_town_closes_the_log() {
    let dir = temp_dir();
    let mut state = state_with_open_log(&dir, &fresh_key("a"));
    let secret = NodeSecret::from_bytes(&[9u8; 32]);
    assert!(state.drop_network(secret, 2, false).is_ok());
    assert_closed(&dir, &state);
}

#[test]
fn a_new_town_without_a_file_closes_the_log() {
    let dir = temp_dir();
    let key_a = fresh_key("a");
    let mut state = state_with_open_log(&dir, &key_a);
    state.file = None;
    assert!(state.save_network_key(&key_a, false).is_ok());
    assert_eq!(state.file_settings.net.log_readers, everyone());
    assert!(state.save_network_key(&fresh_key("b"), false).is_ok());
    assert_eq!(state.file_settings.net.log_readers, None);
    let _ = std::fs::remove_dir_all(dir);
}
