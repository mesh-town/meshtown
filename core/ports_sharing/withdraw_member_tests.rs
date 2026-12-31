//! Open streams and the list of members: an excluded member is cut, a short loss of the link is not.
//! Uses the rig of `withdraw_tests.rs`.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};

use super::tests::{device, echo, eventually, guest_sees_end, open, rig, tcp_table, to_loopback};
use crate::members::access::tally::Ledger;
use crate::members::access::view::Verdicts;
use crate::ports_sharing::test_support::{datagram_frame, spawn_udp_echo, tcp_echo};
use crate::ports_sharing::udp::MAX_UDP_SESSIONS_SERVED;
use crate::ports_sharing::{Audience, Proto, PublishedPortsTable, SharedDevice};
use crate::transport::net::facade::test_support::{pid, within};
use crate::transport::net::PeerId;

/// The list of node 2: members 1 and 3 are listed, `blocked` are blocked by the owner.
fn verdicts(blocked: &[PeerId]) -> Verdicts {
    let ledger = Ledger {
        admitted: [pid(1), pid(3)].into_iter().collect(),
        excluded: BTreeMap::new(),
        admissions: BTreeMap::new(),
        admins: BTreeSet::new(),
        closed: None,
        invited_as: BTreeMap::new(),
        standing: Default::default(),
    };
    Verdicts {
        me: pid(2),
        ledger: Arc::new(ledger),
        blocks: blocked.iter().copied().collect(),
    }
}

#[tokio::test]
async fn excluded_member_is_cut_and_others_stay_tcp() {
    // given: both members use the same device and the data goes both ways
    let echo_port = tcp_echo().await;
    let row = device(Proto::Tcp, 8080, "camera", echo_port, Audience::All);
    let table = PublishedPortsTable::with_devices(vec![], vec![row]);
    let mut rig = rig(table, to_loopback).await;
    for pair in rig.pairs.iter_mut() {
        open(pair, Proto::Tcp, 8080).await;
        echo(pair, b"hi").await;
    }
    // when: the list blocks the first member; the table of ports does not change
    rig.members.access().publish(verdicts(&[pid(1)]));
    // then: the first is cut, the second goes on
    guest_sees_end(&mut rig.pairs[0]).await;
    echo(&mut rig.pairs[1], b"still here").await;
}

#[tokio::test]
async fn excluded_member_is_cut_and_others_stay_udp() {
    // given: both members hold a UDP session to the same device
    let echo_port = spawn_udp_echo().await;
    let row = device(Proto::Udp, 5000, "sensor", echo_port, Audience::All);
    let table = PublishedPortsTable::with_devices(vec![], vec![row]);
    let mut rig = rig(table, to_loopback).await;
    for pair in rig.pairs.iter_mut() {
        open(pair, Proto::Udp, 5000).await;
        echo(pair, &datagram_frame(b"ping")).await;
    }
    // when: the list blocks the first member
    rig.members.access().publish(verdicts(&[pid(1)]));
    // then: the first is cut and its slot is free, the second goes on
    guest_sees_end(&mut rig.pairs[0]).await;
    let slots = rig.udp_sessions.clone();
    eventually("one slot is free", || {
        slots.available_permits() == MAX_UDP_SESSIONS_SERVED - 1
    })
    .await;
    echo(&mut rig.pairs[1], &datagram_frame(b"pong")).await;
}

#[tokio::test]
async fn lost_member_link_does_not_cut_the_stream() {
    // given: a stream that works, the list allows the member
    let echo_port = tcp_echo().await;
    let row = device(Proto::Tcp, 8080, "camera", echo_port, Audience::All);
    let table = PublishedPortsTable::with_devices(vec![], vec![row.clone()]);
    let mut rig = rig(table, to_loopback).await;
    rig.members.access().publish(verdicts(&[]));
    open(&mut rig.pairs[0], Proto::Tcp, 8080).await;
    echo(&mut rig.pairs[0], b"hi").await;
    // when: the link of the member drops for a moment and the owner renames the row
    rig.members.remove_verified_conn(pid(1));
    let renamed = SharedDevice {
        name: "door".into(),
        ..row
    };
    rig.table.set_devices(vec![renamed]);
    tokio::time::sleep(Duration::from_millis(300)).await;
    // then: the access is the same, the stream goes on
    echo(&mut rig.pairs[0], b"still here").await;
}

#[tokio::test]
async fn stop_after_a_harmless_change_cuts_the_stream() {
    // given: a stream that works
    let echo_port = tcp_echo().await;
    let row = device(Proto::Tcp, 8080, "camera", echo_port, Audience::All);
    let table = PublishedPortsTable::with_devices(vec![], vec![row.clone()]);
    let mut rig = rig(table, to_loopback).await;
    open(&mut rig.pairs[0], Proto::Tcp, 8080).await;
    echo(&mut rig.pairs[0], b"hi").await;
    // when: a harmless change is made and the stream gets time to wait again
    let renamed = SharedDevice {
        name: "door".into(),
        ..row
    };
    rig.table.set_devices(vec![renamed]);
    tokio::time::sleep(Duration::from_millis(300)).await;
    echo(&mut rig.pairs[0], b"still here").await;
    // and then the owner stops sharing
    rig.table.set_devices(vec![]);
    // then: the stream ends
    guest_sees_end(&mut rig.pairs[0]).await;
}

#[tokio::test]
async fn stop_sharing_cuts_a_half_closed_tcp_stream() {
    // given: the guest closed its writing side, the device still talks
    let (table, listener, _) = tcp_table("camera", Audience::All).await;
    let mut rig = rig(table, to_loopback).await;
    open(&mut rig.pairs[0], Proto::Tcp, 8080).await;
    let (mut device_side, _) = within("the device accepts", listener.accept())
        .await
        .unwrap();
    rig.pairs[0].send.shutdown().await.unwrap();
    let mut seen = [0u8; 1];
    assert_eq!(within("EOF", device_side.read(&mut seen)).await.unwrap(), 0);
    device_side.write_all(b"data").await.unwrap();
    let mut got = [0u8; 4];
    within("data", rig.pairs[0].recv.read_exact(&mut got))
        .await
        .unwrap();
    assert_eq!(&got, b"data");
    // when: the owner stops sharing
    rig.table.set_devices(vec![]);
    // then: the guest sees the end and writes of the device fail
    guest_sees_end(&mut rig.pairs[0]).await;
    let chunk = [7u8; 4096];
    within("the device write fails", async {
        while device_side.write_all(&chunk).await.is_ok() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await;
}
