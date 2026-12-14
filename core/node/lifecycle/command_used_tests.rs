//! The used site names at a switch of the key and at leaving the network: another network keeps none of them.

use std::sync::Arc;

use super::*;
use crate::config::config_file::{NetSlotId, ProcessSettings};
use crate::members::network_key::NetworkKey;
use crate::ports_sharing::sites::UsedSite;
use crate::proxy::socks5::Target;
use crate::proxy::{ProxyFront, ProxySeat};

const NAME: &str = "wiki.corp.example";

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
fn settings_using_a_name() -> Settings {
    let mut settings = Settings::default();
    settings.net.network_key = Some(crate::node::host::test_keys::managed_text(1));
    settings.net.ports_used_sites = vec![UsedSite {
        name: NAME.into(),
        node: NodeSecret::from_bytes(&[7u8; 32]).peer_id(),
    }];
    settings
}

/// Switches the key of a node without a settings file to the key number `seed`.
fn switch_to(seed: u8) -> (Settings, Arc<NodeCtl>) {
    let mut settings = settings_using_a_name();
    let ctl = NodeCtl::new(&settings);
    ctl.detach(crate::web_gui::NodeStatus::Starting);
    let mut cfg = NodeConfig::for_loopback_test(NetworkKey::from_bytes([1; 32]));
    let key = crate::node::host::test_keys::managed_text(seed);
    let cmd = Cmd::Switch {
        key,
        peers: Vec::new(),
        secret: None,
    };
    let flow = after_command(cmd, &mut cfg, &mut settings, &ctl, &mut relaunch());
    assert!(flow.is_continue());
    (settings, ctl)
}

#[tokio::test]
async fn key_change_without_a_file_clears_used_sites() {
    // when: a node without a settings file takes the key of another network
    let (settings, ctl) = switch_to(2);
    // then: the settings and the controller keep no names
    assert!(settings.net.ports_used_sites.is_empty());
    assert!(ctl.effective_settings().net.ports_used_sites.is_empty());
}

#[tokio::test]
async fn same_key_switch_keeps_used_sites() {
    // when: a node without a settings file takes the key it already has
    let (settings, ctl) = switch_to(1);
    // then: the names stay
    assert_eq!(settings.net.ports_used_sites.len(), 1);
    assert_eq!(ctl.effective_settings().net.ports_used_sites.len(), 1);
}

#[tokio::test]
async fn leaving_network_frees_the_name() {
    // given: a main network that uses a name; the process proxy knows it
    let mut settings = settings_using_a_name();
    let front = ProxyFront::bind(&ProcessSettings {
        socks_port: 0,
        ..ProcessSettings::default()
    })
    .await
    .expect("a free loopback port");
    let seat = Arc::new(ProxySeat::new(Some(front.clone()), NetSlotId::main()));
    let ctl = NodeCtl::new(&settings);
    ctl.set_proxy_seat(NetSlotId::main(), seat);
    let target = Target::Domain(NAME.into());
    assert!(front.nets().used_site(&target).is_some());
    // when: the node leaves its network
    let secret = NodeSecret::from_bytes(&[12u8; 32]);
    forget_network(&mut settings, &ctl, &relaunch(), secret);
    // then: the settings and the proxy keep no name
    assert!(settings.net.ports_used_sites.is_empty());
    assert!(front.nets().used_site(&target).is_none());
    front.close().await;
}
