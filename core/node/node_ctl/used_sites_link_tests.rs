//! Tests for the writer of the used site names: which calls of the controller reach the proxy directory,
//! and that a stopped network keeps its names.

use std::sync::Arc;

use super::NodeCtl;
use crate::config::config_file::{NetSlotId, ProcessSettings, Settings};
use crate::members::network_key::NetworkKey;
use crate::node::{start_node, NodeConfig, RunningNode};
use crate::ports_sharing::sites::UsedSite;
use crate::ports_sharing::PortReach;
use crate::proxy::{ProxyFront, ProxySeat};
use crate::transport::net::NodeSecret;
use crate::web_gui::NodeControl;

const PATH: &str = "ports.used_sites";

fn used(name: &str, host: u8) -> UsedSite {
    UsedSite {
        name: name.to_string(),
        node: NodeSecret::from_bytes(&[host; 32]).peer_id(),
    }
}

struct Fixture {
    ctl: Arc<NodeCtl>,
    front: ProxyFront,
    node: RunningNode,
}

async fn setup() -> Fixture {
    let settings = ProcessSettings {
        socks_port: 0,
        ..ProcessSettings::default()
    };
    let front = ProxyFront::bind(&settings).await.expect("a free port");
    let seat = Arc::new(ProxySeat::new(Some(front.clone()), NetSlotId::main()));
    let ctl = NodeCtl::new(&Settings::default());
    ctl.set_proxy_seat(NetSlotId::main(), seat);
    let key = NetworkKey::generate().unwrap();
    let node = start_node(NodeConfig::for_loopback_test(key))
        .await
        .unwrap();
    Fixture { ctl, front, node }
}

impl Fixture {
    fn names(&self) -> Vec<String> {
        let rows = self.front.nets().used_rows(&NetSlotId::main());
        rows.into_iter().map(|row| row.site.name).collect()
    }

    fn settings_with(&self, list: Vec<UsedSite>) -> Settings {
        let mut settings = self.ctl.effective_settings();
        settings.net.ports_used_sites = list;
        settings
    }
}

#[tokio::test]
async fn replaced_settings_reach_the_directory() {
    // given
    let fx = setup().await;
    // when
    fx.ctl
        .replace_effective_settings(&fx.settings_with(vec![used("wiki.corp.example", 1)]));
    // then
    assert_eq!(fx.names(), vec!["wiki.corp.example"]);
}

#[tokio::test]
async fn live_apply_of_the_path_reaches_the_directory() {
    // given
    let fx = setup().await;
    let settings = fx.settings_with(vec![used("wiki.corp.example", 1)]);
    // when
    fx.ctl.apply_config(&settings, &[PATH]);
    // then
    assert_eq!(fx.names(), vec!["wiki.corp.example"]);
}

#[tokio::test]
async fn live_apply_of_another_path_leaves_the_directory_alone() {
    // given
    let fx = setup().await;
    let settings = fx.settings_with(vec![used("wiki.corp.example", 1)]);
    // when
    fx.ctl.apply_config(&settings, &["ports.sites"]);
    // then
    assert!(fx.names().is_empty());
}

#[tokio::test]
async fn a_seat_set_later_gets_the_names_of_the_settings() {
    // given: settings with a name, and a controller without a seat
    let fx = setup().await;
    let ctl = NodeCtl::new(&fx.settings_with(vec![used("wiki.corp.example", 1)]));
    let seat = Arc::new(ProxySeat::new(Some(fx.front.clone()), NetSlotId::main()));
    // when
    ctl.set_proxy_seat(NetSlotId::main(), seat);
    // then
    assert_eq!(fx.names(), vec!["wiki.corp.example"]);
}

#[tokio::test]
async fn stopped_then_restarted_network_keeps_names() {
    // given: a running network with a name
    let fx = setup().await;
    fx.ctl.node_up(&fx.node);
    fx.ctl
        .replace_effective_settings(&fx.settings_with(vec![used("wiki.corp.example", 1)]));
    // when: the network stops, and later runs again
    fx.ctl.node_down();
    let while_stopped = fx.names();
    fx.ctl.node_up(&fx.node);
    // then: the name stayed the whole time
    assert_eq!(while_stopped, vec!["wiki.corp.example"]);
    assert_eq!(fx.names(), vec!["wiki.corp.example"]);
}

#[tokio::test]
async fn snapshot_lists_a_used_name_that_has_no_record() {
    // given: the settings use a name, and no node shares it
    let fx = setup().await;
    fx.ctl
        .replace_effective_settings(&fx.settings_with(vec![used("wiki.corp.example", 1)]));
    // when
    let rows = fx.ctl.snapshot().ports.network_sites;
    // then
    assert_eq!(rows.len(), 1, "rows: {rows:?}");
    let row = &rows[0];
    assert_eq!(row.name, "wiki.corp.example");
    assert_eq!(row.node, used("wiki.corp.example", 1).node.to_string());
    assert_eq!((row.shared, row.used, row.last_error), (false, true, None));
}

#[tokio::test]
async fn snapshot_carries_the_last_refusal_of_a_used_name() {
    // given: a used name whose last connection was refused
    let fx = setup().await;
    let site = used("wiki.corp.example", 1);
    fx.ctl
        .replace_effective_settings(&fx.settings_with(vec![site.clone()]));
    let net = NetSlotId::main();
    fx.front
        .nets()
        .note_used(&net, &site.name, site.node, Some(PortReach::NotOpened));
    // when
    let rows = fx.ctl.snapshot().ports.network_sites;
    // then
    assert_eq!(rows[0].last_error, Some(PortReach::NotOpened));
}

#[tokio::test]
async fn snapshot_of_a_running_node_lists_the_used_name_too() {
    // given
    let fx = setup().await;
    fx.ctl.attach(&fx.node);
    fx.ctl
        .replace_effective_settings(&fx.settings_with(vec![used("wiki.corp.example", 1)]));
    // when
    let rows = fx.ctl.snapshot().ports.network_sites;
    // then: the other node is not a member of this one
    assert_eq!(rows.len(), 1, "rows: {rows:?}");
    assert!(!rows[0].online);
}
