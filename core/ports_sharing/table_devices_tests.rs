//! The device list in the table of our own publications: order, precedence, and the kept check state.

use std::net::SocketAddrV4;
use std::time::Duration;

use tokio::time::timeout;

use super::*;
use crate::ports_sharing::types::Published;

fn p(port: u16, name: &str) -> Published {
    Published {
        port,
        proto: Proto::Tcp,
        name: name.into(),
        audience: Audience::All,
    }
}

fn dev(port: u16, address: &str) -> SharedDevice {
    SharedDevice {
        port,
        proto: Proto::Tcp,
        name: "dev".into(),
        audience: Audience::Nodes(vec![]),
        address: address.parse::<SocketAddrV4>().unwrap(),
    }
}

fn addr(text: &str) -> SocketAddrV4 {
    text.parse().unwrap()
}

#[test]
fn published_row_wins_over_device() {
    // given: a port and a device with the same protocol and port, in a table built with both
    let t = PublishedPortsTable::with_devices(vec![p(80, "own")], vec![dev(80, "10.0.0.5:80")]);
    // then: the target is the own port and the audience is the port's
    let share = t.share_of(Proto::Tcp, 80).unwrap();
    assert_eq!(share.target, ShareTarget::Local(80));
    assert_eq!(share.audience, Audience::All);
    assert_eq!(t.published_with_state().len(), 1);
    // and: the same holds when the device list is set later
    let t = PublishedPortsTable::new(vec![p(80, "own")]);
    t.set_devices(vec![dev(80, "10.0.0.5:80")]);
    assert_eq!(t.target_of(Proto::Tcp, 80), Some(ShareTarget::Local(80)));
}

#[test]
fn device_row_leads_to_its_address() {
    let t = PublishedPortsTable::with_devices(vec![p(80, "own")], vec![dev(8080, "10.0.0.5:80")]);
    assert_eq!(
        t.target_of(Proto::Tcp, 8080),
        Some(ShareTarget::Device(addr("10.0.0.5:80")))
    );
    assert_eq!(
        t.share_of(Proto::Tcp, 8080).unwrap().audience,
        Audience::Nodes(vec![])
    );
    assert_eq!(t.target_of(Proto::Tcp, 9999), None);
    // and: the rows list ports first, then devices
    let ports: Vec<u16> = t
        .published_with_state()
        .into_iter()
        .map(|(row, _)| row.port)
        .collect();
    assert_eq!(ports, vec![80, 8080]);
}

#[test]
fn each_list_keeps_the_other() {
    let t = PublishedPortsTable::with_devices(vec![p(80, "own")], vec![dev(8080, "10.0.0.5:80")]);
    t.set_published(vec![p(81, "own")]);
    assert_eq!(t.published_with_state().len(), 2);
    assert!(t.target_of(Proto::Tcp, 8080).is_some());
    t.set_devices(vec![]);
    let ports: Vec<u16> = t
        .published_with_state()
        .into_iter()
        .map(|(row, _)| row.port)
        .collect();
    assert_eq!(ports, vec![81]);
}

#[test]
fn changed_device_drops_kept_state() {
    // given: a device whose check passed
    let t = PublishedPortsTable::with_devices(vec![], vec![dev(8080, "10.0.0.5:80")]);
    t.set_local_state(
        Proto::Tcp,
        8080,
        ShareTarget::Device(addr("10.0.0.5:80")),
        LocalState::Ok,
    );
    // when: the same device is set again
    t.set_devices(vec![dev(8080, "10.0.0.5:80")]);
    // then: the state is kept
    assert_eq!(t.published_with_state()[0].1, LocalState::Ok);
    // when: the address changes
    t.set_devices(vec![dev(8080, "10.0.0.6:80")]);
    // then: the state is unknown again
    assert_eq!(t.published_with_state()[0].1, LocalState::Unknown);
}

#[test]
fn a_device_never_inherits_the_state_of_a_port() {
    // given: a port and a device with the same entry text on one pair; the port row wins and its check passed
    let same = SharedDevice {
        name: "own".into(),
        audience: Audience::All,
        ..dev(8080, "10.0.0.5:80")
    };
    let t = PublishedPortsTable::with_devices(vec![p(8080, "own")], vec![same]);
    t.set_local_state(Proto::Tcp, 8080, ShareTarget::Local(8080), LocalState::Ok);
    // when: the port goes away and the same row now leads to the device
    t.set_published(vec![]);
    // then: the entry text is equal, but the state is unknown again
    let rows = t.published_with_state();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].1, LocalState::Unknown);
}

#[tokio::test]
async fn set_devices_wakes_waiter() {
    let t = PublishedPortsTable::new(vec![]);
    let n = t.changed_signal();
    let waiter = crate::node::output::spawn(async move { n.notified().await });
    tokio::task::yield_now().await;
    t.set_devices(vec![dev(8080, "10.0.0.5:80")]);
    timeout(Duration::from_secs(1), waiter)
        .await
        .unwrap()
        .unwrap();
}

#[test]
fn late_check_result_does_not_mark_the_new_target() {
    // given: a device row whose address changes while its check is still running
    let t = PublishedPortsTable::with_devices(vec![], vec![dev(8080, "10.0.0.5:80")]);
    t.set_devices(vec![dev(8080, "10.0.0.6:80")]);
    // when: the late result of the old address arrives
    let old = ShareTarget::Device(addr("10.0.0.5:80"));
    t.set_local_state(Proto::Tcp, 8080, old, LocalState::Refused);
    // then: the new row stays unchecked
    assert_eq!(t.published_with_state()[0].1, LocalState::Unknown);
    // and a result for the new address is taken
    let new = ShareTarget::Device(addr("10.0.0.6:80"));
    t.set_local_state(Proto::Tcp, 8080, new, LocalState::Ok);
    assert_eq!(t.published_with_state()[0].1, LocalState::Ok);
}
