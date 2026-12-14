//! Tests of the refusals of a used name: every reason ends in a refusal for the client. Nothing else is
//! asked: not the exit, not the direct path, not the resolver, not another member.

use super::rig_support::{Host, Rig, PLAIN, STAND};
use crate::config::config_file::NetSlotId;
use crate::ports_sharing::frame::PORT_FRAME_VERSION;
use crate::ports_sharing::test_support::scripted;
use crate::ports_sharing::PortReach;
use crate::transport::net::facade::test_support::Probe;

/// Opens the used names of `rig` with both logins and checks the refusal and the four other ways.
async fn assert_refused(rig: &Rig, want: PortReach, text: &str) {
    let main = NetSlotId::main();
    for (name, direct) in [(STAND, false), (STAND, true), (PLAIN, false), (PLAIN, true)] {
        let refused = rig.open(name, 80, direct).await.err().expect("a refusal");
        assert_eq!(
            refused.outcome.result,
            format!("refused: {text}"),
            "{name} {direct}"
        );
        assert_eq!(
            refused.timed_out,
            want == PortReach::TimedOut,
            "{name} {direct}"
        );
    }
    let errors: Vec<_> = rig
        .nets
        .used_rows(&main)
        .iter()
        .map(|r| r.last_error)
        .collect();
    assert_eq!(errors, vec![Some(want); 2]);
    rig.others.assert_untouched().await;
}

async fn used_rig(host: Host) -> Rig {
    let rig = Rig::start(host).await;
    rig.use_names(&NetSlotId::main(), &[STAND, PLAIN]);
    rig
}

#[tokio::test]
async fn offline_host_is_refused_and_exit_gets_nothing() {
    let rig = used_rig(Host::Offline).await;
    assert_refused(&rig, PortReach::Offline, "member is offline").await;
}

#[tokio::test]
async fn removed_record_still_goes_to_host_and_is_refused() {
    // given: the host no longer shares the names
    let rig = used_rig(Host::NoRecords).await;

    // then: it answers "not published" and that is the end
    assert_refused(&rig, PortReach::NotOpened, "the port is not published").await;
}

#[tokio::test]
async fn host_that_cannot_reach_the_site_is_refused() {
    let rig = used_rig(Host::LookupFails).await;
    assert_refused(&rig, PortReach::NoService, "the port does not respond").await;
}

#[tokio::test]
async fn host_with_an_unknown_code_is_refused() {
    let unknown = scripted(&[PORT_FRAME_VERSION, 99]);
    let rig = used_rig(Host::Handler(unknown)).await;
    assert_refused(&rig, PortReach::Failed, "unknown reply code").await;
}

#[tokio::test]
async fn stream_end_without_a_code_is_a_refusal() {
    // given: the host closes the stream without a reply
    let silent = scripted(&[]);
    let rig = used_rig(Host::Handler(silent)).await;

    // when
    let refused = rig.open(STAND, 80, false).await.err().expect("a refusal");

    // then: a refusal that says no reply came, and no other way was tried
    assert!(refused
        .outcome
        .result
        .starts_with("refused: reply not received"));
    assert!(!refused.timed_out);
    rig.others.assert_untouched().await;
}

#[tokio::test(start_paused = true)]
async fn host_that_never_answers_is_refused_as_a_timeout() {
    // given: the host takes the stream and never replies
    let rig = used_rig(Host::Handler(Probe::new())).await;

    // then
    assert_refused(&rig, PortReach::TimedOut, "deadline expired (10 s)").await;
}

#[tokio::test]
async fn stopped_network_still_refuses() {
    // given: the names are known, the network is not running
    let rig = used_rig(Host::Real).await;
    rig.nets.remove(&NetSlotId::main());

    // then
    let text = "the network of this site is not running";
    assert_refused(&rig, PortReach::Offline, text).await;
    assert!(rig.main.calls.lookups().is_empty());
}

#[tokio::test]
async fn same_name_in_two_networks_is_refused() {
    // given: the same name in two networks, both hosts up
    let mut rig = Rig::start(Host::Real).await;
    let other = NetSlotId::parse("abcdef").expect("a valid slot");
    let other_calls = rig.add_net(&other, Host::Real).await;
    rig.use_names(&NetSlotId::main(), &[STAND]);
    rig.use_names(&other, &[STAND]);

    // when
    let refused = rig.open(STAND, 80, false).await.err().expect("a refusal");
    let direct = rig.open(STAND, 80, true).await.err().expect("a refusal");

    // then: no host is asked and nothing else is tried
    let text = "refused: the name is used in more than one network";
    assert_eq!(
        (refused.outcome.result, direct.outcome.result),
        (text.into(), text.into())
    );
    assert!(rig.main.calls.lookups().is_empty() && other_calls.lookups().is_empty());
    rig.others.assert_untouched().await;
}

#[tokio::test]
async fn other_host_of_same_name_is_never_dialed() {
    // given: the host of the name is offline; another member is up
    let rig = used_rig(Host::Offline).await;

    // when
    let _ = rig.open(STAND, 80, false).await;

    // then: the other member heard nothing
    let [_, _, _, other] = rig.others.counts().await;
    assert_eq!(other, 0);
}
