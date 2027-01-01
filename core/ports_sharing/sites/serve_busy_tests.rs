//! A guest's request over a limit, of lookups or of places: `BUSY` at once, the state of the row stays.

use std::sync::Arc;

use tokio::io::AsyncWriteExt;
use tokio::sync::Notify;

use super::gate::LookupGate;
use super::reach::SiteIo;
use super::serve_support::eventually;
use super::serve_support::{
    fake_io, ip, reply_code, rig_placed, rig_with, site, Answer, Calls, SITE_IP,
};
use super::types::SiteState;
use crate::ports_sharing::frame::{encode_site_request, SiteRequest, PORT_CODE_BUSY};
use crate::ports_sharing::places::Places;
use crate::ports_sharing::test_support::tcp_echo;
use crate::ports_sharing::types::Audience;

#[tokio::test]
async fn lookup_over_the_limit_is_busy_and_keeps_the_state() {
    // given: one place for lookups, taken by a lookup that waits at a gate
    let gate = Arc::new(Notify::new());
    let calls = Calls::default();
    let answer = Answer::Gate(gate.clone(), vec![ip(SITE_IP)]);
    let io = SiteIo {
        gate: LookupGate::new(1),
        ..fake_io(&calls, answer, 1)
    };
    let rig = rig_with(
        vec![site("stand.corp", &[80], Audience::All)],
        calls.clone(),
        io,
    )
    .await;
    let mut held = rig.stream(1).await;
    let frame = encode_site_request(&SiteRequest {
        name: "stand.corp".into(),
        port: 80,
    });
    held.send.write_all(&frame).await.unwrap();
    eventually("the lookup started", || calls.lookups().len() == 1).await;
    // when: a second member asks
    let (_second, code) = rig.ask(3, "stand.corp", 80).await;
    // then: it gets BUSY at once, no second lookup runs and the state is unchanged
    assert_eq!(code, PORT_CODE_BUSY);
    assert_eq!(calls.lookups().len(), 1);
    assert_eq!(rig.sites.sites_with_state()[0].1, SiteState::Unknown);
    // and: the first request still finishes
    gate.notify_one();
    assert_eq!(reply_code(&mut held).await, 3);
}

#[tokio::test]
async fn site_over_the_share_is_busy_before_the_lookup() {
    // given: five places, one member holds four, which is its share
    let calls = Calls::default();
    let io = fake_io(&calls, Answer::Ips(vec![ip(SITE_IP)]), tcp_echo().await);
    let sites = vec![site("stand.corp", &[80], Audience::All)];
    // the limits differ, so a site that takes a UDP place shows
    let places = Places::new(5, 100);
    let rig = rig_placed(sites, calls.clone(), io, places.clone()).await;
    let mut open = Vec::new();
    for _ in 0..4 {
        let (pair, code) = rig.ask(1, "stand.corp", 80).await;
        assert_eq!(code, 0);
        open.push(pair);
    }
    assert_eq!((places.tcp.live(), places.udp.live()), (4, 0));
    rig.sites
        .set_state("stand.corp", 80, SiteState::ClosedAddress);
    // when: it asks for one more
    let (_over, code) = rig.ask(1, "stand.corp", 80).await;
    // then: BUSY, no lookup for it and the state is unchanged
    assert_eq!(code, PORT_CODE_BUSY);
    assert_eq!(calls.lookups().len(), 4);
    assert_eq!(rig.sites.sites_with_state()[0].1, SiteState::ClosedAddress);
}
