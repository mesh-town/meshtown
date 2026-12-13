//! The device list reaches the running node: at start, through `apply_config` on an attached node, and
//! through `attach` when the list arrived before the node.

use std::net::SocketAddrV4;

use super::*;
use crate::members::network_key::NetworkKey;
use crate::node::node_ctl::snapshot::{collect, DocCache};
use crate::node::NodeConfig;
use crate::ports_sharing::{Audience, Proto, Published, SharedDevice};
use crate::web_gui::NodeControl;

fn device(port: u16, address: &str) -> SharedDevice {
    SharedDevice {
        port,
        proto: Proto::Tcp,
        name: "camera".into(),
        audience: Audience::All,
        address: address.parse::<SocketAddrV4>().unwrap(),
    }
}

fn settings_with(devices: Vec<SharedDevice>) -> Settings {
    let mut s = Settings::default();
    s.net.ports_devices = devices;
    s
}

fn shown_ports(node: &RunningNode) -> Vec<u16> {
    let rows = node.ports.published_with_state();
    rows.into_iter().map(|(p, _)| p.port).collect()
}

async fn start_node(devices: Vec<SharedDevice>) -> RunningNode {
    let mut cfg = NodeConfig::for_loopback_test(NetworkKey::generate().unwrap());
    cfg.settings.ports_devices = devices;
    crate::node::start_node(cfg).await.unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn devices_in_the_start_settings_are_in_the_table() {
    let node = start_node(vec![device(8080, "10.1.2.3:80")]).await;
    assert_eq!(shown_ports(&node), vec![8080]);
    node.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn devices_applied_to_an_attached_node_reach_the_table() {
    // given: an attached node without devices
    let ctl = NodeCtl::new(&Settings::default());
    let node = start_node(vec![]).await;
    ctl.attach(&node);
    assert!(shown_ports(&node).is_empty());
    // when: the path `ports.devices` is applied live
    ctl.apply_config(
        &settings_with(vec![device(9090, "10.1.2.4:80")]),
        &["ports.devices"],
    );
    // then: the table has the row
    assert_eq!(shown_ports(&node), vec![9090]);
    ctl.detach(NodeStatus::Stopping);
    node.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn devices_applied_before_attach_reach_the_table_on_attach() {
    let ctl = NodeCtl::new(&Settings::default());
    ctl.apply_config(
        &settings_with(vec![device(9091, "10.1.2.5:80")]),
        &["ports.devices"],
    );
    let node = start_node(vec![]).await;
    assert!(shown_ports(&node).is_empty());
    ctl.attach(&node);
    assert_eq!(shown_ports(&node), vec![9091]);
    ctl.detach(NodeStatus::Stopping);
    node.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn snapshot_shows_the_address_of_a_device_only() {
    // given: a node with a port 80 and a device 8080
    let node = start_node(vec![device(8080, "10.1.2.3:80")]).await;
    node.ports.set_published(vec![Published {
        port: 80,
        proto: Proto::Tcp,
        name: "web".into(),
        audience: Audience::All,
    }]);
    // when: the snapshot is collected
    let snap = collect(&node, None, &mut DocCache::default()).await.snap;
    // then: only the device row shows an address
    let device_of = |port: u16| {
        let rows = &snap.ports.published;
        rows.iter().find(|r| r.port == port).unwrap().device.clone()
    };
    assert_eq!(device_of(80), None);
    assert_eq!(device_of(8080), Some("10.1.2.3:80".to_string()));
    node.shutdown().await;
}
