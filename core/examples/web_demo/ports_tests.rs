use meshtown_core::ports_sharing::sites::{Site, UsedSite};
use meshtown_core::ports_sharing::{Audience, PortReach};

use super::*;
use crate::managed::DemoRole;
use crate::node::{DemoNetworkOptions, DemoNode};

fn node(offline_peers: u64) -> DemoNode {
    let opts = DemoNetworkOptions {
        offline_peers,
        no_exit_peers: 0,
        admission_refused: false,
        dht_joined: false,
        dht_nodes: 0,
        me_excluded: false,
        members_pending: false,
        managed: DemoRole::Root,
    };
    DemoNode::new(1, 1.0, 10, false, opts, Default::default())
}

fn used_by(st: &DemoState, peer: usize, name: &str) -> UsedSite {
    UsedSite {
        name: name.to_string(),
        node: st.peers[peer].id_full,
    }
}

#[test]
fn members_share_two_sites_and_nothing_is_used() {
    let n = node(0);
    let st = n.state.lock().unwrap();
    let rows = demo_ports(&st).network_sites;
    let names: Vec<_> = rows.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, ["wiki.corp.example", "files.corp.example"]);
    assert_eq!(rows[0].ports, [443, 80]);
    assert!(rows
        .iter()
        .all(|r| r.shared && !r.used && r.last_error.is_none()));
}

#[test]
fn own_sites_follow_the_settings() {
    let n = node(0);
    let mut st = n.state.lock().unwrap();
    st.settings.net.ports_sites = vec![Site {
        name: "blog.example".to_string(),
        ports: vec![443],
        audience: Audience::All,
    }];
    let own = demo_ports(&st).own_sites;
    assert_eq!(own.len(), 1);
    assert_eq!(
        (own[0].name.as_str(), own[0].state.as_str()),
        ("blog.example", "unknown")
    );
    assert_eq!(own[0].ports, [443]);
}

#[test]
fn a_used_name_is_marked_used_and_nothing_else() {
    let n = node(0);
    let mut st = n.state.lock().unwrap();
    st.settings.net.ports_used_sites = vec![used_by(&st, 0, "wiki.corp.example")];
    let rows = demo_ports(&st).network_sites;
    assert_eq!(rows.len(), 2);
    assert_eq!(rows.iter().filter(|r| r.used).count(), 1);
    assert!(rows[0].used && !rows[1].used);
}

#[test]
fn a_used_name_without_a_record_is_gone() {
    let n = node(0);
    let mut st = n.state.lock().unwrap();
    st.settings.net.ports_used_sites = vec![used_by(&st, 1, "wiki.corp.example")];
    let rows = demo_ports(&st).network_sites;
    let gone = rows.last().unwrap();
    assert_eq!(rows.len(), 3);
    assert!(!gone.shared && gone.used && gone.ports.is_empty());
    assert_eq!(gone.node_name.as_deref(), Some("peer-two"));
}

#[test]
fn a_used_name_of_an_offline_member_shows_the_reason() {
    let n = node(2);
    let mut st = n.state.lock().unwrap();
    st.settings.net.ports_used_sites = vec![used_by(&st, 0, "wiki.corp.example")];
    let rows = demo_ports(&st).network_sites;
    assert!(!rows[0].online);
    assert_eq!(rows[0].last_error, Some(PortReach::Offline));
    assert_eq!(rows[1].last_error, None);
}
