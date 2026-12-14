//! Tests of the way a used name takes: to its host, in the network of the name, whatever the login or the
//! route is. Every test also looks at the four other ways (exit, direct path, resolver, another member).

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

use super::rig_support::{Host, Rig, HOST, PLAIN, STAND};
use crate::config::config_file::NetSlotId;
use crate::node::output::short_peer_id;
use crate::ports_sharing::PortReach;
use crate::proxy::path::{relay_bytes, OpenedUpstream};
use crate::transport::net::facade::test_support::{pid, within};

fn other_net() -> NetSlotId {
    NetSlotId::parse("abcdef").expect("a valid slot")
}

/// Relays the opened connection to a local socket, sends `bytes` and returns what comes back.
async fn echoed(rig: &Rig, opened: OpenedUpstream, bytes: &[u8]) -> Vec<u8> {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (client, accepted) = tokio::join!(TcpStream::connect(addr), listener.accept());
    let (mut client, server) = (client.unwrap(), accepted.unwrap().0);
    let route = rig.main.cfg.route.clone();
    crate::node::output::spawn(async move { relay_bytes(opened, &route, server, &[]).await });
    client.write_all(bytes).await.unwrap();
    let mut back = vec![0u8; bytes.len()];
    within("echo", client.read_exact(&mut back)).await.unwrap();
    back
}

#[tokio::test]
async fn used_name_goes_to_its_host() {
    // given
    let rig = Rig::start(Host::Real).await;
    rig.use_names(&NetSlotId::main(), &[STAND]);

    // when
    let opened = rig
        .open(STAND, 80, false)
        .await
        .ok()
        .expect("the host opens");

    // then
    assert_eq!(
        opened.route_label,
        format!("site {}", short_peer_id(&pid(HOST)))
    );
    assert_eq!(rig.main.calls.lookups(), vec![STAND.to_string()]);
    rig.others.assert_untouched().await;
}

#[tokio::test]
async fn guest_opens_site_by_real_name() {
    // given: the host shares the name; the site behind it echoes
    let rig = Rig::start(Host::Real).await;
    rig.use_names(&NetSlotId::main(), &[STAND]);

    // when: the browser writes the name in capitals with a dot at the end
    let opened = rig
        .open("STAND.Example.", 80, false)
        .await
        .ok()
        .expect("the host opens");
    let back = echoed(&rig, opened, b"hello site").await;

    // then: the bytes made the whole way and nothing else was touched
    assert_eq!(back, b"hello site");
    assert_eq!(rig.main.calls.lookups(), vec![STAND.to_string()]);
    rig.others.assert_untouched().await;
}

#[tokio::test]
async fn direct_login_uses_the_site() {
    // given: both names are used; one has an address of its own at the guest, one needs the resolver
    let rig = Rig::start(Host::Real).await;
    rig.use_names(&NetSlotId::main(), &[STAND, PLAIN]);

    // when: the connections carry the `direct` mark
    let first = rig.open(STAND, 80, true).await.is_ok();
    let second = rig.open(PLAIN, 80, true).await.is_ok();

    // then
    assert!(first && second, "both open at the host");
    assert_eq!(rig.main.calls.lookups(), vec![STAND, PLAIN]);
    rig.others.assert_untouched().await;
}

#[tokio::test]
async fn unused_shared_name_takes_usual_route() {
    // given: the host shares both names, the guest uses only one
    let rig = Rig::start(Host::Real).await;
    rig.use_names(&NetSlotId::main(), &[STAND]);

    // when: the other name is requested
    let _ = rig.open(PLAIN, 80, false).await;

    // then: it went to the exit and the host heard nothing
    let [resolver, direct, exit, other] = rig.others.counts().await;
    assert_eq!((resolver, direct, other), (0, 0, 0));
    assert!(exit > 0, "the usual route is the exit");
    assert!(rig.main.calls.lookups().is_empty());
}

#[tokio::test]
async fn counters_see_the_other_paths() {
    // given: no name is used, so every path is open
    let rig = Rig::start(Host::Real).await;

    // when: a direct connection to each name
    let _ = rig.open(STAND, 80, true).await;
    let _ = rig.open(PLAIN, 80, true).await;

    // then: the direct path and the resolver saw them
    let [resolver, direct, _, _] = rig.others.counts().await;
    assert_eq!(direct, 1, "the address of the first name is its own");
    assert!(resolver > 0, "the second name needs the resolver");
}

#[tokio::test]
async fn any_port_of_a_used_name_goes_to_the_host() {
    // given
    let rig = Rig::start(Host::Real).await;
    let main = NetSlotId::main();
    rig.use_names(&main, &[STAND]);

    // when: a port the host does not share
    let refused = rig
        .open(STAND, 8080, false)
        .await
        .err()
        .expect("not shared");

    // then: the host refused it, and no other way was tried
    assert_eq!(refused.outcome.result, "refused: the port is not published");
    assert_eq!(
        rig.nets.used_rows(&main)[0].last_error,
        Some(PortReach::NotOpened)
    );
    rig.others.assert_untouched().await;
}

#[tokio::test]
async fn failure_is_noted_and_success_clears_it() {
    // given
    let rig = Rig::start(Host::Real).await;
    let main = NetSlotId::main();
    rig.use_names(&main, &[STAND]);
    let _ = rig.open(STAND, 8080, false).await;
    assert_eq!(
        rig.nets.used_rows(&main)[0].last_error,
        Some(PortReach::NotOpened)
    );

    // when: the next connection opens
    let opened = rig.open(STAND, 80, false).await;

    // then
    assert!(opened.is_ok());
    assert_eq!(rig.nets.used_rows(&main)[0].last_error, None);
}

#[tokio::test]
async fn site_in_a_network_other_than_the_proxy_one_is_dialed_there() {
    // given: the host of the proxy network is offline; the name is used in another network with a live host
    let mut rig = Rig::start(Host::Offline).await;
    let other = other_net();
    let calls = rig.add_net(&other, Host::Real).await;
    rig.use_names(&other, &[STAND]);

    // when
    let opened = rig.open(STAND, 80, false).await;

    // then: the other network's host answered
    assert!(opened.is_ok());
    assert_eq!(calls.lookups(), vec![STAND.to_string()]);
    assert!(rig.main.calls.lookups().is_empty());
    rig.others.assert_untouched().await;
}

#[tokio::test]
async fn stop_using_restores_usual_route() {
    // given: a used name goes to its host
    let rig = Rig::start(Host::Real).await;
    let main = NetSlotId::main();
    rig.use_names(&main, &[STAND]);
    assert!(rig.open(STAND, 80, false).await.is_ok());
    assert_eq!(rig.main.calls.lookups(), vec![STAND.to_string()]);

    // when: the guest stops using the name, and the name is requested again
    rig.use_names(&main, &[]);
    let _ = rig.open(STAND, 80, false).await;

    // then: the second request went to the exit and the host heard only the first
    let [_, _, exit, _] = rig.others.counts().await;
    assert!(exit > 0, "the usual route is the exit");
    assert_eq!(rig.main.calls.lookups().len(), 1);
}
