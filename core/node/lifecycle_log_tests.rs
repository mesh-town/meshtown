//! A log that was closed stays closed for the next start attempt, although the cycle holds an older copy.

use super::super::first_start::start_with_retry;
use super::*;
use crate::ports_sharing::types::Audience;
use crate::web_gui::NodeStatus;

fn open_log() -> (Settings, Arc<NodeCtl>, NodeConfig) {
    let mut settings = Settings::default();
    settings.net.network_key = Some(key_text(1));
    settings.net.log_readers = Some(Audience::All);
    let ctl = NodeCtl::new(&settings);
    ctl.detach(NodeStatus::Starting);
    let mut cfg = NodeConfig::for_loopback_test(NetworkKey::from_bytes([1; 32]));
    cfg.settings.log_readers = Some(Audience::All);
    (settings, ctl, cfg)
}

fn close_log(settings: &Settings, ctl: &NodeCtl) {
    let mut closed = settings.clone();
    closed.net.log_readers = None;
    ctl.apply_config(&closed, &["log.readers"]);
}

#[tokio::test]
async fn a_log_closed_during_a_failed_start_stays_closed() {
    let (settings, ctl, cfg) = open_log();
    let mut seen = Vec::new();
    let attempt = || {
        seen.push(attempt_config(&cfg, &ctl).settings.log_readers);
        let first = seen.len() == 1;
        if first {
            close_log(&settings, &ctl);
        }
        std::future::ready(match first {
            true => Err(anyhow::Error::new(crate::node::start::AnnounceFailed(
                "no network".into(),
            ))),
            false => Ok(Some(())),
        })
    };
    let retry = || ctl.detach(NodeStatus::Starting);
    start_with_retry(|| false, retry, attempt)
        .await
        .expect("the second try");
    assert_eq!(seen, [Some(Audience::All), None]);
}

#[tokio::test]
async fn a_bad_new_key_does_not_open_a_closed_log() {
    let (mut settings, ctl, mut cfg) = open_log();
    close_log(&settings, &ctl);
    let cmd = Cmd::Switch {
        key: "not a key at all".to_string(),
        peers: Vec::new(),
        secret: None,
    };
    let flow = after_command(cmd, &mut cfg, &mut settings, &ctl, &mut test_relaunch());
    assert!(flow.is_continue());
    assert_eq!(attempt_config(&cfg, &ctl).settings.log_readers, None);
}
