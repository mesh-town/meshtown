//! The `ports` section of the demo node's snapshot: its own publications and shared devices come from the settings (after a
//! PUT `/api/config` `apply_config` puts the new lists there), while "Network ports" is one fixture: the first demo member
//! publishes TCP port 9000 and a UDP port 5353. A port opened here (`ports.opened`) is shown as listening.
//! Sites work the same way: the sites of this node come from the settings (`ports.sites`), the names of the members are two
//! fixtures (one per demo member), and a name in `ports.used_sites` is shown as used. A used name without a fixture is a
//! record that is gone.

use meshtown_core::ports_sharing::{PortReach, Proto};
use meshtown_core::web_gui::{NetPort, NetSite, OpenedInfo, OwnPort, OwnSite, PortsInfo};

use crate::node::DemoState;

const FIXTURE_PORT: u16 = 9000;
const FIXTURE_NAME: &str = "demo-web";
const FIXTURE_UDP_PORT: u16 = 5353;
const FIXTURE_UDP_NAME: &str = "demo-dns";
/// The site names of the demo members: the first and the second member, in this order.
const FIXTURE_SITES: [(&str, &[u16]); 2] = [
    ("wiki.corp.example", &[443, 80]),
    ("files.corp.example", &[8443]),
];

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

fn own_sites(st: &DemoState) -> Vec<OwnSite> {
    let sites = st.settings.net.ports_sites.iter();
    sites
        .map(|s| OwnSite {
            name: s.name.clone(),
            ports: s.ports.clone(),
            state: "unknown".to_string(),
        })
        .collect()
}

fn is_used(st: &DemoState, node: &str, name: &str) -> bool {
    let used = &st.settings.net.ports_used_sites;
    used.iter()
        .any(|u| u.node.to_string() == node && u.name == name)
}

// A used name of a member that is offline was refused: the row shows why.
fn site_row(st: &DemoState, peer: usize, name: &str, ports: &[u16]) -> Option<NetSite> {
    let p = st.peers.get(peer)?;
    let node = p.id_full.to_string();
    let used = is_used(st, &node, name);
    Some(NetSite {
        online: p.online,
        node_name: p.name.clone(),
        name: name.to_string(),
        ports: ports.to_vec(),
        shared: true,
        last_error: (used && !p.online).then_some(PortReach::Offline),
        used,
        node,
    })
}

// A used name that no member shares now: the row stays so that the guest can stop using it.
fn gone_row(st: &DemoState, node: &str, name: &str) -> NetSite {
    let peer = st.peers.iter().find(|p| p.id_full.to_string() == node);
    NetSite {
        node: node.to_string(),
        node_name: peer.and_then(|p| p.name.clone()),
        online: peer.is_some_and(|p| p.online),
        name: name.to_string(),
        ports: vec![],
        shared: false,
        used: true,
        last_error: None,
    }
}

fn fixture_sites(st: &DemoState) -> Vec<NetSite> {
    let rows = FIXTURE_SITES.iter().enumerate();
    rows.filter_map(|(i, (name, ports))| site_row(st, i, name, ports))
        .collect()
}

fn network_sites(st: &DemoState) -> Vec<NetSite> {
    let mut rows = fixture_sites(st);
    for u in &st.settings.net.ports_used_sites {
        let node = u.node.to_string();
        let shown = rows.iter().any(|r| r.node == node && r.name == u.name);
        if !shown {
            rows.push(gone_row(st, &node, &u.name));
        }
    }
    rows
}

pub(crate) fn demo_ports(st: &DemoState) -> PortsInfo {
    PortsInfo {
        published: own_rows(st),
        network: fixture_rows(st),
        own_sites: own_sites(st),
        network_sites: network_sites(st),
    }
}

#[cfg(test)]
#[path = "ports_tests.rs"]
mod tests;
