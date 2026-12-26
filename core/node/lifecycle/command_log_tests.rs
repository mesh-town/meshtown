//! A new town and leaving a town close the log, also without a settings file.

use std::sync::Arc;

use super::*;
use crate::members::network_key::NetworkKey;
use crate::ports_sharing::types::Audience;
use crate::transport::net::NodeSecret;
use crate::web_gui::NodeControl;

fn relaunch() -> Relaunch {
    Relaunch {
        file: None,
        cli: crate::config::config_file::CliOverrides::default(),
        secret: NodeSecret::from_bytes(&[11u8; 32]),
        initial_domains: Vec::new(),
        blocked_domains: Vec::new(),
        test_net: None,
    }
}

/// Settings of the network with key number 1 that use one name.
fn with_open_log() -> (Settings, Arc<NodeCtl>) {
    let mut settings = Settings::default();
    settings.net.network_key = Some(crate::node::host::test_keys::managed_text(1));
    settings.net.log_readers = Some(Audience::All);
    let ctl = NodeCtl::new(&settings);
    ctl.detach(crate::web_gui::NodeStatus::Starting);
    (settings, ctl)
}

/// The settings, the controller and the node settings after the node takes the key of town `seed`.
fn switch_with(seed: u8, mut relaunch: Relaunch) -> (Settings, Arc<NodeCtl>, NodeConfig) {
    let (mut settings, ctl) = with_open_log();
    let mut cfg = NodeConfig::for_loopback_test(NetworkKey::from_bytes([1; 32]));
    cfg.settings.log_readers = Some(Audience::All);
    let cmd = Cmd::Switch {
        key: crate::node::host::test_keys::managed_text(seed),
        peers: Vec::new(),
        secret: None,
    };
    let flow = after_command(cmd, &mut cfg, &mut settings, &ctl, &mut relaunch);
    assert!(flow.is_continue());
    (settings, ctl, cfg)
}

#[tokio::test]
async fn a_switch_without_a_file_closes_the_log() {
    let (settings, ctl, cfg) = switch_with(2, relaunch());
    assert_eq!(cfg.settings.log_readers, None);
    assert_eq!(settings.net.log_readers, None);
    assert_eq!(ctl.effective_settings().net.log_readers, None);
}

#[tokio::test]
async fn a_switch_with_an_unreadable_file_closes_the_log() {
    let mut with_file = relaunch();
    let missing = std::env::temp_dir().join("meshtown-no-such-dir/config.json");
    with_file.file = Some(Arc::new(crate::config::config_file::MainFile(missing)));
    let (_, _, cfg) = switch_with(2, with_file);
    assert_eq!(cfg.settings.log_readers, None);
}

#[tokio::test]
async fn a_switch_closes_the_log_that_a_flag_opened() {
    let mut pinned = relaunch();
    let all = serde_json::json!("all");
    let set = crate::config::config_file::FieldSet::check("log.readers", all);
    pinned.cli.set_fields = vec![set.expect("the flag value")];
    let (_, _, cfg) = switch_with(2, pinned);
    assert_eq!(cfg.settings.log_readers, None);
}

#[tokio::test]
async fn the_same_town_keeps_the_log_open() {
    let (settings, _, cfg) = switch_with(1, relaunch());
    assert_eq!(settings.net.log_readers, Some(Audience::All));
    assert_eq!(cfg.settings.log_readers, Some(Audience::All));
}

#[tokio::test]
async fn a_log_closed_since_the_start_stays_closed_without_a_file() {
    // given: the page closed the log after the start; the copy of the cycle loop still has it open
    let (mut settings, ctl) = with_open_log();
    let mut closed = settings.clone();
    closed.net.log_readers = None;
    ctl.apply_config(&closed, &["log.readers"]);
    // when: the node restarts with the same key and no settings file
    let mut cfg = NodeConfig::for_loopback_test(NetworkKey::from_bytes([1; 32]));
    let cmd = Cmd::Switch {
        key: crate::node::host::test_keys::managed_text(1),
        peers: Vec::new(),
        secret: None,
    };
    let flow = after_command(cmd, &mut cfg, &mut settings, &ctl, &mut relaunch());
    // then: the log stays closed
    assert!(flow.is_continue());
    assert_eq!(cfg.settings.log_readers, None);
    assert_eq!(settings.net.log_readers, None);
    assert_eq!(ctl.effective_settings().net.log_readers, None);
}

#[tokio::test]
async fn leaving_a_town_closes_the_log() {
    let (mut settings, ctl) = with_open_log();
    let secret = NodeSecret::from_bytes(&[12u8; 32]);
    forget_network(&mut settings, &ctl, &relaunch(), secret);
    assert_eq!(settings.net.log_readers, None);
    assert_eq!(ctl.effective_settings().net.log_readers, None);
}

/// The settings file holds town `seed` with an open log; the node restarts in town 1.
fn restart_over_file_of(seed: u8) -> Option<Audience> {
    let dir = std::env::temp_dir().join(format!("log-restart-{seed}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a folder");
    let file = crate::config::config_file::MainFile(dir.join("config.json"));
    let mut with_file = relaunch();
    let mut stored = Settings::default();
    stored.net.network_key = Some(crate::node::host::test_keys::managed_text(seed));
    stored.net.log_readers = Some(Audience::All);
    let secret = with_file.secret.clone();
    crate::config::config_file::SettingsFile::save(&file, None, 0, &secret, &stored)
        .expect("the file");
    with_file.file = Some(Arc::new(file));
    let (_, _, cfg) = switch_with(1, with_file);
    let _ = std::fs::remove_dir_all(dir);
    cfg.settings.log_readers
}

#[tokio::test]
async fn a_restart_does_not_take_the_log_list_of_another_town() {
    assert_eq!(restart_over_file_of(2), None);
}

#[tokio::test]
async fn a_restart_takes_the_log_list_of_its_own_town() {
    assert_eq!(restart_over_file_of(1), Some(Audience::All));
}
