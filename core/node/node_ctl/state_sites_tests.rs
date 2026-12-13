//! The site list reaches the running node: at start, through `apply_config` on an attached node, and
//! through `attach` when the list arrived before the node.

use super::*;
use crate::members::network_key::NetworkKey;
use crate::node::node_ctl::snapshot::{collect, DocCache};
use crate::node::NodeConfig;
use crate::ports_sharing::{Audience, Site};
use crate::web_gui::NodeControl;

fn site(name: &str, port: u16) -> Site {
    Site {
        name: name.into(),
        ports: vec![port],
        audience: Audience::All,
    }
}

fn settings_with(sites: Vec<Site>) -> Settings {
    let mut s = Settings::default();
    s.net.ports_sites = sites;
    s
}

fn shown(node: &RunningNode) -> Vec<String> {
    let rows = node.sites.sites_with_state();
    rows.into_iter().map(|(s, _)| s.name).collect()
}

async fn start_node(sites: Vec<Site>) -> RunningNode {
    let mut cfg = NodeConfig::for_loopback_test(NetworkKey::generate().unwrap());
    cfg.settings.ports_sites = sites;
    crate::node::start_node(cfg).await.unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn sites_in_the_start_settings_are_in_the_table() {
    let node = start_node(vec![site("stand", 443)]).await;
    assert_eq!(shown(&node), ["stand"]);
    node.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn sites_apply_live_without_restart() {
    let ctl = NodeCtl::new(&Settings::default());
    let node = start_node(vec![]).await;
    ctl.attach(&node);
    assert!(shown(&node).is_empty());
    ctl.apply_config(&settings_with(vec![site("wiki", 80)]), &["ports.sites"]);
    assert_eq!(shown(&node), ["wiki"]);
    ctl.detach(NodeStatus::Stopping);
    node.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn sites_applied_before_attach_reach_the_table_on_attach() {
    let ctl = NodeCtl::new(&Settings::default());
    ctl.apply_config(&settings_with(vec![site("early", 80)]), &["ports.sites"]);
    let node = start_node(vec![]).await;
    assert!(shown(&node).is_empty());
    ctl.attach(&node);
    assert_eq!(shown(&node), ["early"]);
    ctl.detach(NodeStatus::Stopping);
    node.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn snapshot_lists_own_sites_with_state() {
    let node = start_node(vec![site("stand", 443)]).await;
    let snap = collect(&node, None, &mut DocCache::default()).await.snap;
    let rows = &snap.ports.own_sites;
    assert_eq!(rows.len(), 1);
    assert_eq!(
        (
            rows[0].name.as_str(),
            rows[0].ports.clone(),
            rows[0].state.as_str()
        ),
        ("stand", vec![443], "unknown")
    );
    node.shutdown().await;
}
