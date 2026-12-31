//! An open site stream ends when the access ends: a lost member, a changed audience, a removed site.
//! A change that does not touch the stream leaves it open.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Duration;

use tokio::io::AsyncWriteExt;
use tokio::sync::Notify;

use super::serve_support::{echo, eventually, ip, rig, sees_end, site, Answer, Rig, SITE_IP};
use crate::members::access::tally::Ledger;
use crate::members::access::view::Verdicts;
use crate::ports_sharing::frame::{PORT_CODE_OK, PORT_CODE_REFUSED};
use crate::ports_sharing::test_support::tcp_echo;
use crate::ports_sharing::types::Audience;
use crate::transport::net::facade::test_support::pid;
use crate::transport::net::{PeerId, StreamPair};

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

/// A host with the site `stand.corp` on ports 80 and 81 and two member nodes with open streams.
async fn two_open() -> (Rig, StreamPair, StreamPair) {
    let port = tcp_echo().await;
    let rows = vec![site("stand.corp", &[80, 81], Audience::All)];
    let rig = rig(rows, Answer::Ips(vec![ip(SITE_IP)]), port).await;
    rig.members.access().publish(verdicts(&[]));
    let (mut first, a) = rig.ask(1, "stand.corp", 80).await;
    let (mut second, b) = rig.ask(3, "stand.corp", 80).await;
    assert_eq!([a, b], [PORT_CODE_OK; 2]);
    echo(&mut first, b"one").await;
    echo(&mut second, b"two").await;
    (rig, first, second)
}

#[tokio::test]
async fn excluded_member_loses_open_site_stream() {
    let (rig, mut first, mut second) = two_open().await;
    rig.members.access().publish(verdicts(&[pid(1)]));
    sees_end(&mut first).await;
    echo(&mut second, b"still here").await;
}

#[tokio::test]
async fn audience_change_cuts_open_stream_and_refuses_new() {
    let (rig, mut first, mut second) = two_open().await;
    // when: the owner limits the site to node 3
    let only = Audience::Nodes(vec![pid(3)]);
    rig.sites
        .set_sites(vec![site("stand.corp", &[80, 81], only)]);
    // then: node 1 is cut, node 3 stays, a new request of node 1 is refused
    sees_end(&mut first).await;
    echo(&mut second, b"still here").await;
    let (_pair, code) = rig.ask(1, "stand.corp", 80).await;
    assert_eq!(code, PORT_CODE_REFUSED);
}

#[tokio::test]
async fn stop_sharing_cuts_open_site_stream() {
    let (rig, mut first, mut second) = two_open().await;
    rig.sites.set_sites(vec![]);
    sees_end(&mut first).await;
    sees_end(&mut second).await;
}

#[tokio::test]
async fn removed_port_cuts_only_its_stream() {
    let (rig, mut first, _second) = two_open().await;
    let (mut other, code) = rig.ask(1, "stand.corp", 81).await;
    assert_eq!(code, PORT_CODE_OK);
    echo(&mut other, b"on 81").await;
    rig.sites
        .set_sites(vec![site("stand.corp", &[81], Audience::All)]);
    sees_end(&mut first).await;
    echo(&mut other, b"still on 81").await;
}

#[tokio::test]
async fn other_site_change_keeps_the_stream() {
    let (rig, mut first, mut second) = two_open().await;
    // when: another site appears, the other port stays, the audience of another site changes
    let rows = vec![
        site("stand.corp", &[80, 81], Audience::All),
        site("wiki.corp", &[443], Audience::Nodes(vec![pid(9)])),
    ];
    rig.sites.set_sites(rows);
    tokio::time::sleep(Duration::from_millis(300)).await;
    // then: both streams go on
    echo(&mut first, b"still one").await;
    echo(&mut second, b"still two").await;
    // and: the same holds for a lost link of a member
    rig.members.remove_verified_conn(pid(1));
    tokio::time::sleep(Duration::from_millis(300)).await;
    echo(&mut first, b"again").await;
}

#[tokio::test]
async fn access_closed_during_lookup_makes_no_connection() {
    // given: a lookup that waits at a gate
    let gate = Arc::new(Notify::new());
    let answer = Answer::Gate(gate.clone(), vec![ip(SITE_IP)]);
    let rig = rig(vec![site("stand.corp", &[80], Audience::All)], answer, 1).await;
    let mut pair = rig.stream(1).await;
    let frame = crate::ports_sharing::encode_site_request(&crate::ports_sharing::SiteRequest {
        name: "stand.corp".into(),
        port: 80,
    });
    pair.send.write_all(&frame).await.unwrap();
    let calls = rig.calls.clone();
    eventually("the lookup started", || calls.lookups().len() == 1).await;
    // when: the owner removes the site during the lookup, then the lookup answers
    rig.sites.set_sites(vec![]);
    gate.notify_one();
    // then: the guest sees the end and nothing was connected
    sees_end(&mut pair).await;
    assert!(rig.calls.connects().is_empty());
}
