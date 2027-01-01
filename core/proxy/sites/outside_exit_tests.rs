//! Tests of the address check of an outside client before the route choice: the exit does not see a target that
//! is given as a closed number.

use std::net::{IpAddr, Ipv4Addr};

use super::rig_support::{Host, Rig, PLAIN};
use crate::proxy::open::{open_request, ClientKind};
use crate::proxy::path::{OpenRefused, OpenedUpstream};
use crate::proxy::socks5::Target;
use crate::transport::net::facade::test_support::within;

const WANT: &str = "refused: closed for outside clients";

async fn open(rig: &Rig, kind: ClientKind, target: Target) -> Result<OpenedUpstream, OpenRefused> {
    let opening = open_request(&rig.main.cfg, &rig.nets, &target, 80, kind, "test");
    within("the opening", opening).await
}

fn number(text: &str) -> Target {
    Target::Ip(text.parse::<IpAddr>().expect(text))
}

fn name(text: &str) -> Target {
    Target::Domain(text.to_string())
}

async fn refused_text(rig: &Rig, target: Target) -> String {
    match open(rig, ClientKind::Outside, target.clone()).await {
        Ok(_) => panic!("{target} opened for an outside client"),
        Err(refused) => {
            assert_eq!(refused.outcome.route_label, "outside", "{target}");
            refused.outcome.result
        }
    }
}

#[tokio::test]
async fn outside_literal_is_refused_before_the_exit() {
    let rig = Rig::start_recording(Host::Real).await;
    assert_eq!(refused_text(&rig, number("10.0.0.5")).await, WANT);
    rig.others.assert_untouched().await;
}

#[tokio::test]
async fn outside_literal_sent_as_a_name_is_refused() {
    let rig = Rig::start_recording(Host::Real).await;
    for text in ["10.0.0.5", "::ffff:10.0.0.5"] {
        assert_eq!(refused_text(&rig, name(text)).await, WANT, "{text}");
    }
    rig.others.assert_untouched().await;
}

#[tokio::test]
async fn outside_own_address_is_refused_before_the_exit() {
    let rig = Rig::start_recording(Host::Real).await;
    let own = Ipv4Addr::new(45, 67, 89, 10);
    crate::transport::net::outside_addr::process().note(Some(own));
    assert_eq!(refused_text(&rig, number("45.67.89.10")).await, WANT);
    rig.others.assert_untouched().await;
}

#[tokio::test]
async fn outside_public_targets_go_to_the_exit() {
    let rig = Rig::start_recording(Host::Real).await;
    for (streams, target) in [(1, number("93.184.216.34")), (2, name(PLAIN))] {
        let opened = open(&rig, ClientKind::Outside, target.clone()).await;
        assert!(opened.is_ok(), "{target} must open");
        assert_eq!(rig.others.counts().await, [0, 0, streams, 0], "{target}");
    }
}

#[tokio::test]
async fn member_outside_literal_goes_to_the_exit() {
    let rig = Rig::start_recording(Host::Real).await;
    let opened = open(&rig, ClientKind::OutsideMember, number("10.0.0.5")).await;
    assert!(opened.is_ok(), "a member reaches the address");
    assert_eq!(rig.others.counts().await, [0, 0, 1, 0]);
}
