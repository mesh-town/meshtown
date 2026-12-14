//! A guest asks the host for a site: the order of the checks, the lookup, the addresses and the state.
//! Two nodes over `MemNet`; the lookup and the connection are fakes (see `serve_support.rs`).

use tokio::io::AsyncWriteExt;
use tokio::net::TcpListener;

use super::serve_support::{echo, ip, rig, site, Answer, OWN, SITE_IP};
use super::types::SiteState;
use crate::ports_sharing::frame::{
    PORT_CODE_BAD_REQUEST, PORT_CODE_CONNECT_FAILED, PORT_CODE_NOT_PUBLISHED, PORT_CODE_OK,
    PORT_CODE_REFUSED,
};
use crate::ports_sharing::sites::serve_support::reply_code;
use crate::ports_sharing::test_support::tcp_echo;
use crate::ports_sharing::types::Audience;
use crate::transport::net::facade::test_support::pid;

fn good() -> Answer {
    Answer::Ips(vec![ip(SITE_IP)])
}

#[tokio::test]
async fn unlisted_name_is_not_published_without_lookup() {
    let rig = rig(vec![site("stand.corp", &[80], Audience::All)], good(), 1).await;
    let (_pair, code) = rig.ask(1, "other.corp", 80).await;
    assert_eq!(code, PORT_CODE_NOT_PUBLISHED);
    assert!(rig.calls.lookups().is_empty());
    assert!(rig.calls.connects().is_empty());
}

#[tokio::test]
async fn unlisted_port_is_not_published() {
    let rig = rig(vec![site("stand.corp", &[80], Audience::All)], good(), 1).await;
    let (_pair, code) = rig.ask(1, "stand.corp", 8080).await;
    assert_eq!(code, PORT_CODE_NOT_PUBLISHED);
    assert!(rig.calls.lookups().is_empty());
}

#[tokio::test]
async fn outsider_is_refused_without_lookup() {
    // given: the site is open to everyone, but node 4 is not a member
    let rig = rig(vec![site("stand.corp", &[80], Audience::All)], good(), 1).await;
    // when: node 4 asks for a listed name, and for an unlisted one
    let (_p1, listed) = rig.ask(4, "stand.corp", 80).await;
    let (_p2, unlisted) = rig.ask(4, "other.corp", 80).await;
    // then: both are refused and nothing is looked up
    assert_eq!([listed, unlisted], [PORT_CODE_REFUSED; 2]);
    assert!(rig.calls.lookups().is_empty());
}

#[tokio::test]
async fn non_member_of_the_audience_is_refused_without_lookup() {
    let only = Audience::Nodes(vec![pid(9)]);
    let rig = rig(vec![site("stand.corp", &[80], only)], good(), 1).await;
    let (_pair, code) = rig.ask(1, "stand.corp", 80).await;
    assert_eq!(code, PORT_CODE_REFUSED);
    assert!(rig.calls.lookups().is_empty());
}

#[tokio::test]
async fn connects_only_to_checked_addresses() {
    // given: a site whose address is a private one and a listener behind the fake connection
    let port = tcp_echo().await;
    let rig = rig(vec![site("stand.corp", &[80], Audience::All)], good(), port).await;
    // when: a member asks with a name in capitals and a dot at the end
    let (mut pair, code) = rig.ask(1, "Stand.Corp.", 80).await;
    // then: the lookup ran once with the stored name, the connection went to the address of the answer
    assert_eq!(code, PORT_CODE_OK);
    assert_eq!(rig.calls.lookups(), ["stand.corp"]);
    assert_eq!(
        rig.calls.connects(),
        [format!("{SITE_IP}:80").parse().unwrap()]
    );
    echo(&mut pair, b"hello site").await;
    assert_eq!(rig.sites.sites_with_state()[0].1, SiteState::Ok);
}

#[tokio::test]
async fn closed_answers_are_skipped() {
    // given: the answer holds loopback (both families), the own address and one private address
    let port = tcp_echo().await;
    let ips = ["127.0.0.1", "::1", OWN, "198.18.0.5", SITE_IP]
        .map(ip)
        .to_vec();
    let rig = rig(
        vec![site("stand.corp", &[80], Audience::All)],
        Answer::Ips(ips),
        port,
    )
    .await;
    // when: a member asks
    let (_pair, code) = rig.ask(1, "stand.corp", 80).await;
    // then: only the private address is tried
    assert_eq!(code, PORT_CODE_OK);
    assert_eq!(
        rig.calls.connects(),
        [format!("{SITE_IP}:80").parse().unwrap()]
    );
}

#[tokio::test]
async fn all_closed_answers_fail_with_closed_address() {
    let ips = ["127.0.0.1", "::1", OWN].map(ip).to_vec();
    let rig = rig(
        vec![site("stand.corp", &[80], Audience::All)],
        Answer::Ips(ips),
        1,
    )
    .await;
    let (_pair, code) = rig.ask(1, "stand.corp", 80).await;
    assert_eq!(code, PORT_CODE_CONNECT_FAILED);
    assert!(rig.calls.connects().is_empty());
    assert_eq!(rig.sites.sites_with_state()[0].1, SiteState::ClosedAddress);
}

#[tokio::test]
async fn fake_dns_answer_sets_closed_address() {
    let answer = Answer::Ips(vec![ip("198.18.0.5")]);
    let rig = rig(vec![site("stand.corp", &[80], Audience::All)], answer, 1).await;
    let (_pair, code) = rig.ask(1, "stand.corp", 80).await;
    assert_eq!(code, PORT_CODE_CONNECT_FAILED);
    assert_eq!(rig.sites.sites_with_state()[0].1, SiteState::ClosedAddress);
}

#[tokio::test]
async fn local_host_aliases_with_loopback_answers_are_closed() {
    for (name, loopback) in [
        ("localhost.localdomain", "127.0.0.1"),
        ("ip6-localhost", "::1"),
    ] {
        let answer = Answer::Ips(vec![ip(loopback)]);
        let rig = rig(vec![site(name, &[80], Audience::All)], answer, 1).await;
        let (_pair, code) = rig.ask(1, name, 80).await;
        assert_eq!(code, PORT_CODE_CONNECT_FAILED, "{name}");
        assert!(rig.calls.connects().is_empty(), "{name}");
        assert_eq!(rig.sites.sites_with_state()[0].1, SiteState::ClosedAddress);
    }
}

#[tokio::test]
async fn empty_answer_and_error_set_no_answer() {
    for answer in [Answer::Ips(vec![]), Answer::Error] {
        let rig = rig(vec![site("stand.corp", &[80], Audience::All)], answer, 1).await;
        let (_pair, code) = rig.ask(1, "stand.corp", 80).await;
        assert_eq!(code, PORT_CODE_CONNECT_FAILED);
        assert_eq!(rig.sites.sites_with_state()[0].1, SiteState::NoAnswer);
    }
}

#[tokio::test]
async fn refused_connection_sets_no_answer() {
    // given: the address is fine, but nothing listens behind the fake connection
    let free = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = free.local_addr().unwrap().port();
    drop(free);
    let rig = rig(vec![site("stand.corp", &[80], Audience::All)], good(), port).await;
    let (_pair, code) = rig.ask(1, "stand.corp", 80).await;
    assert_eq!(code, PORT_CODE_CONNECT_FAILED);
    assert_eq!(rig.sites.sites_with_state()[0].1, SiteState::NoAnswer);
}

#[tokio::test]
async fn second_port_does_not_change_the_state() {
    // given: a site with two ports; its name has no address
    let rows = vec![site("stand.corp", &[80, 81], Audience::All)];
    let rig = rig(rows, Answer::Error, 1).await;
    // when: a request for the second port fails
    let (_p, code) = rig.ask(1, "stand.corp", 81).await;
    // then: the refusal comes, the state of the row stays unknown
    assert_eq!(code, PORT_CODE_CONNECT_FAILED);
    assert_eq!(rig.sites.sites_with_state()[0].1, SiteState::Unknown);
    // when: a request for the first port fails
    let (_p, code) = rig.ask(1, "stand.corp", 80).await;
    // then: the state is set
    assert_eq!(code, PORT_CODE_CONNECT_FAILED);
    assert_eq!(rig.sites.sites_with_state()[0].1, SiteState::NoAnswer);
}

#[tokio::test]
async fn bad_site_frames_are_bad_requests_without_lookup() {
    let rig = rig(vec![site("stand.corp", &[80], Audience::All)], good(), 1).await;
    let frames: [&[u8]; 4] = [
        &[3, 0, 80, 0],
        &[3, 0, 0, 5, b's', b't', b'a', b'n', b'd'],
        &[
            3, 0, 80, 9, b'l', b'o', b'c', b'a', b'l', b'h', b'o', b's', b't',
        ],
        &[3, 0, 80, 255],
    ];
    for frame in frames {
        let mut pair = rig.stream(1).await;
        pair.send.write_all(frame).await.unwrap();
        assert_eq!(
            reply_code(&mut pair).await,
            PORT_CODE_BAD_REQUEST,
            "{frame:?}"
        );
    }
    // and: a cut frame ends with a bad request as soon as the guest closes its side
    let mut pair = rig.stream(1).await;
    pair.send.write_all(&[3, 0, 80, 5, b's']).await.unwrap();
    pair.send.shutdown().await.unwrap();
    assert_eq!(reply_code(&mut pair).await, PORT_CODE_BAD_REQUEST);
    assert!(rig.calls.lookups().is_empty());
}
