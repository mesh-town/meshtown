//! The `ports` section of the demo node's snapshot: its own publications and shared devices come from the settings (after a
//! PUT `/api/config` `apply_config` puts the new lists there), while "Network ports" is one fixture: the first demo member
//! publishes TCP port 9000 and a UDP port 5353. A port opened here (`ports.opened`) is shown as listening.

use meshtown_core::ports_sharing::Proto;
use meshtown_core::web_gui::{NetPort, OpenedInfo, OwnPort, PortsInfo};

use crate::node::DemoState;

const FIXTURE_PORT: u16 = 9000;
const FIXTURE_NAME: &str = "demo-web";
const FIXTURE_UDP_PORT: u16 = 5353;
const FIXTURE_UDP_NAME: &str = "demo-dns";

fn own_rows(st: &DemoState) -> Vec<OwnPort> {
    let net = &st.settings.net;
    let apps = net
        .ports_published
        .iter()
        .map(|p| (p.port, p.proto, &p.name, None));
    let devices = net
        .ports_devices
        .iter()
        .map(|d| (d.port, d.proto, &d.name, Some(d.address.to_string())));
    apps.chain(devices)
        .map(|(port, proto, name, device)| OwnPort {
            port,
            proto,
            name: name.clone(),
            local: "unknown".to_string(),
            device,
        })
        .collect()
}

fn opened_info(st: &DemoState, node: &str, proto: Proto, port: u16) -> Option<OpenedInfo> {
    st.settings
        .net
        .ports_opened
        .iter()
        .find(|o| o.node.to_string() == node && o.proto == proto && o.port == port)
        .map(|o| OpenedInfo {
            local: o.local,
            state: "listening".to_string(),
            error: None,
            last_error: None,
        })
}

fn fixture_row(st: &DemoState, proto: Proto, port: u16, name: &str) -> Option<NetPort> {
    let p = st.peers.first()?;
    let node = p.id_full.to_string();
    let web_url = match (proto, p.name.as_ref()) {
        (Proto::Tcp, Some(n)) => Some(format!("http://{n}.meshtown:{port}")),
        _ => None,
    };
    Some(NetPort {
        opened: opened_info(st, &node, proto, port),
        node,
        node_name: p.name.clone(),
        online: p.online,
        port,
        proto,
        name: name.to_string(),
        published: true,
        web_url,
    })
}

fn fixture_rows(st: &DemoState) -> Vec<NetPort> {
    [
        fixture_row(st, Proto::Tcp, FIXTURE_PORT, FIXTURE_NAME),
        fixture_row(st, Proto::Udp, FIXTURE_UDP_PORT, FIXTURE_UDP_NAME),
    ]
    .into_iter()
    .flatten()
    .collect()
}

pub(crate) fn demo_ports(st: &DemoState) -> PortsInfo {
    PortsInfo {
        published: own_rows(st),
        network: fixture_rows(st),
        own_sites: vec![],
        network_sites: vec![],
    }
}
